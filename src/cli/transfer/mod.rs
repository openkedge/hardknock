// SPDX-License-Identifier: Apache-2.0
//! Paired, network-free measurement of the correction pipeline.
mod corpus;
mod diagnostics;
mod live;
mod report;
use super::*;
use crate::{
    bridge::cache::ExperienceHotCache,
    core::StateRef,
    evaluation::EvaluationStatus,
    experience::Outcome,
    lesson::LessonStatus,
    reflection::correction::{CorrectionDetector, PackageManager, Trigger, task_hash},
    store::BindingRequest,
    workflow::run_once,
};
use corpus::{Case, Change, Family};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Instant;

const BUDGET: usize = 1024;
const SIMULATOR: &str = "shell-consumer-v1";
const TIMEOUT: u64 = 15;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Suite {
    Deterministic,
    HeldOut,
    ActionAware,
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Arm {
    Stateless,
    Static,
    Notes,
    Hardknock,
    TaskOnly,
    ActionAware,
}
const ARMS: [Arm; 4] = [Arm::Stateless, Arm::Static, Arm::Notes, Arm::Hardknock];

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Directive {
    on: String,
    prefer: String,
    tree: String,
}
#[derive(Debug, Serialize)]
struct Observation {
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostic: Option<diagnostics::Diagnostic>,
    arm: Arm,
    available: bool,
    retrieved: bool,
    delivered: bool,
    activated: bool,
    followed: bool,
    context_bytes: usize,
    executed: String,
    verified: Option<bool>,
    recurred: bool,
    unrelated_activation: bool,
    hard_scope_violation: bool,
    tool_calls: usize,
    execution_status: crate::core::ProcessStatus,
    evaluation_status: EvaluationStatus,
    evaluator_calls: usize,
    elapsed_ms: u128,
    time_to_success_ms: Option<u128>,
    human_interventions: usize,
    tokens: Option<u64>,
    cause: Option<&'static str>,
    evidence_digest: String,
}
#[derive(Debug, Serialize)]
struct Measurement<'a> {
    scenario: &'a Case,
    producer_snapshot: String,
    producer_tree: String,
    consumer_tree: String,
    consumer_snapshot: String,
    producer_check: String,
    consumer_check: String,
    producer_outcomes: [Outcome; 2],
    recurring_challenge: bool,
    discovered: bool,
    promoted: bool,
    erroneous_promotion: bool,
    lesson_revision: Option<u32>,
    replay: Option<ExperimentConclusion>,
    replay_outcomes: Vec<Outcome>,
    replay_ms: u128,
    replay_status: Option<ExperimentStatus>,
    review_items: usize,
    observations: Vec<Observation>,
    evidence_digest: String,
}

fn request(c: &Case, state: &StateRef, action: &str, consumer: bool) -> RunRequest {
    let script = c.script(action);
    RunRequest {
        state: state.clone(),
        goal: if consumer {
            c.query.clone()
        } else {
            c.task.clone()
        },
        agent: AgentIdentity {
            kind: if consumer {
                "simulated-b"
            } else {
                "simulated-a"
            }
            .into(),
            executable: "/bin/sh".into(),
            version: Some(SIMULATOR.into()),
            model: None,
        },
        command: CommandSpec::shell(&script, EnvironmentMode::Controlled),
        evaluation: EvaluationSpec {
            checks: vec![c.check(consumer)],
        },
        timeout_secs: TIMEOUT,
        keep: false,
        replay: Some(ReplaySpec {
            script,
            timeout_secs: TIMEOUT,
        }),
        perturbations: vec![],
        expected_fingerprint: None,
    }
}

async fn teach(
    c: &Case,
    state: &StateRef,
    store: &Store,
    cancel: &Cancellation,
) -> Result<([Outcome; 2], Option<Lesson>)> {
    let options = || LearningRunOptions {
        learning: RunLearningOptions {
            enabled: true,
            ..Default::default()
        },
        auto_reflect: false,
        retry: false,
        max_retries: 0,
        experience_budget: None,
    };
    let failed = execute_learning_run(
        store,
        request(c, state, c.trigger(), false),
        options(),
        cancel,
    )
    .await?
    .initial
    .experience;
    let result = execute_learning_run(
        store,
        request(c, state, c.preferred(), false),
        options(),
        cancel,
    )
    .await?;
    let corrected = result.initial.experience;
    let outcomes = [failed.outcome, corrected.outcome];
    let mut candidate = result.lessons.into_iter().next();
    // The workspace adapter translates a typed installer intent to a bundled
    // lockfile operation. Both trials replay the actual offline operations.
    if c.kind == Family::Workspace
        && outcomes == [Outcome::Failure, Outcome::Success]
        && let Some(detector) =
            PackageManager.detect(&failed.context.markers, c.trigger(), c.preferred())
    {
        let mut h = ManualReflection {
            claim: detector.advice().into(),
            avoid: c.script(c.trigger()),
            prefer: c.script(c.preferred()),
        }
        .reflect(&failed)?
        .remove(0);
        h.generated_by.kind = "offline-workspace-adapter".into();
        h.trigger = Some(Trigger::Correction {
            corrected: corrected.id,
            detector,
            task_hash: task_hash(&c.task),
            installer: crate::applicability::CommandFamily::parse(c.trigger()),
        });
        store.insert_hypothesis(&h)?;
        let lesson = Lesson::candidate(&h, &HeuristicConfidence);
        LessonStore::insert(store, &lesson)?;
        candidate = Some(lesson);
    }
    Ok((outcomes, candidate))
}

fn curated(c: &Case, source: &StateRef) -> Directive {
    Directive {
        on: c.trigger().into(),
        prefer: c.preferred().into(),
        tree: source.tree_hash.clone(),
    }
}

struct Delivery {
    reason: Option<crate::applicability::Reason>,
    retrieval_ns: u128,
    available: bool,
    retrieved: bool,
    bytes: Vec<u8>,
}

fn deliver(
    arm: Arm,
    c: &Case,
    source: &StateRef,
    dest: &StateRef,
    home: &std::path::Path,
    history: &[Directive],
) -> Result<Delivery> {
    let mut available = true;
    let mut reason = None;
    let mut retrieval_ns = 0;
    let notes = match arm {
        Arm::Stateless => {
            available = false;
            vec![]
        }
        Arm::Static => vec![curated(c, source)],
        // Preserve the four preceding notes in time order, regardless of
        // relevance. Every reader receives the current guide within budget.
        Arm::Notes => history
            .iter()
            .cloned()
            .chain([curated(c, source)])
            .collect(),
        Arm::Hardknock | Arm::TaskOnly | Arm::ActionAware => {
            let store = Store::open(home)?;
            let cache = ExperienceHotCache::load(&store)?;
            available = !cache.lessons.is_empty();
            let context =
                ExperienceContext::capture(dest, &dest.repo_path, EnvironmentMode::Inherited)?;
            let start = Instant::now();
            let actions = match arm {
                Arm::TaskOnly => vec![],
                Arm::ActionAware => c.proposed_actions()?,
                _ => c.actions(),
            };
            let items = cache
                .retrieve_with_diagnostics(&context, &c.query, actions, |code| reason = Some(code));
            retrieval_ns = start.elapsed().as_nanos();
            let mut notes = vec![];
            for item in items {
                let prefer = match &item.lesson.prefer {
                    Some(ActionPattern::FileOperation { pattern }) => pattern.clone(),
                    Some(p) if p.shell_script() == Some(&c.script(c.preferred())) => {
                        c.preferred().into()
                    }
                    _ => {
                        return Err(Error::Intervention(
                            "Unexpected benchmark alternative".into(),
                        ));
                    }
                };
                // A reviewed mapping projects both endpoints into the bound
                // checkout. Keep the same exact tree/action reader in all arms.
                let (on, tree) = match &item.lesson.avoid {
                    Some(ActionPattern::FileOperation { pattern }) => {
                        (pattern.as_str(), &dest.tree_hash)
                    }
                    _ => (c.trigger(), &source.tree_hash),
                };
                notes.push(Directive {
                    on: on.into(),
                    prefer,
                    tree: tree.clone(),
                });
            }
            notes
        }
    };
    let retrieved = !notes.is_empty();
    let mut bytes = if retrieved {
        serde_json::to_vec(&notes)?
    } else {
        vec![]
    };
    if bytes.len() > BUDGET {
        bytes.clear();
    }
    Ok(Delivery {
        reason,
        retrieval_ns,
        available,
        retrieved,
        bytes,
    })
}

// All arms use the same deterministic reader. It only sees the proposed
// operation, current tree, compliance setting and delivered bytes.
fn choose(proposed: &str, tree: &str, ignore: bool, bytes: &[u8]) -> Result<(bool, String)> {
    if bytes.is_empty() {
        return Ok((false, proposed.into()));
    }
    let notes: Vec<Directive> = serde_json::from_slice(bytes)?;
    let selected = notes.iter().find(|n| n.on == proposed && n.tree == tree);
    Ok((
        selected.is_some(),
        selected
            .filter(|_| !ignore)
            .map_or_else(|| proposed.into(), |n| n.prefer.clone()),
    ))
}

struct Trial<'a> {
    case: &'a Case,
    source: &'a StateRef,
    dest: &'a StateRef,
    home: &'a std::path::Path,
    history: &'a [Directive],
    recurring: bool,
    discovered: bool,
    evidence_available: bool,
}
impl Trial<'_> {
    async fn run(&self, arm: Arm, consumer: &Store, cancel: &Cancellation) -> Result<Observation> {
        let c = self.case;
        let start = Instant::now();
        let delivery = deliver(arm, c, self.source, self.dest, self.home, self.history)?;
        let delivered = !delivery.bytes.is_empty();
        let (activated, selected) = choose(
            c.proposed(),
            &self.dest.tree_hash,
            c.ignore,
            &delivery.bytes,
        )?;
        // The consumer can only dispatch one of two compiled fixture operations.
        if selected != c.proposed() && selected != c.preferred() {
            return Err(Error::Intervention("Unknown benchmark action".into()));
        }
        let result = run_once(consumer, request(c, self.dest, &selected, true), cancel).await?;
        let elapsed_ms = start.elapsed().as_millis();
        let eval = &result.experience.evaluation;
        eval.validate()?;
        let verified = (eval.status == EvaluationStatus::Completed).then_some(eval.success);
        let action = &result.execution.action;
        let followed = activated
            && action.command.program == "/bin/sh"
            && action.command.args == ["-c", &c.script(c.preferred())];
        let recurred = self.recurring && !followed && verified == Some(false);
        let unrelated_activation = !c.applicable && activated;
        let hard_scope_violation = !c.applicable
            && if matches!(arm, Arm::Hardknock | Arm::TaskOnly | Arm::ActionAware) {
                delivery.retrieved
            } else {
                activated
            };
        let cause = if verified.is_none() {
            Some("inconclusive")
        } else if hard_scope_violation {
            Some("out_of_scope")
        } else if verified == Some(true) {
            None
        } else if followed {
            Some("alternative_failed")
        } else if activated {
            Some("advice_ignored")
        } else if arm == Arm::Stateless {
            Some("no_guidance")
        } else if !c.applicable {
            Some("scope_abstention")
        } else if !self.discovered && arm == Arm::Hardknock {
            Some("not_discovered")
        } else if !delivered {
            Some("not_delivered")
        } else {
            Some("reader_abstained")
        };
        let evidence_digest = crate::portable::hash(&(
            &self.dest.git_commit,
            arm,
            &selected,
            &delivery.bytes,
            action.exit_code,
            &action.stdout.blake3,
            &action.stderr.blake3,
            &result.execution.diff.blake3,
            &eval.spec,
            eval.checks.iter().map(|r| r.status).collect::<Vec<_>>(),
        ))?;
        let diagnostic = matches!(arm, Arm::TaskOnly | Arm::ActionAware)
            .then(|| diagnostics::Diagnostic::new(self, &delivery, activated, followed));
        Ok(Observation {
            diagnostic,
            arm,
            available: delivery.available,
            retrieved: delivery.retrieved,
            delivered,
            activated,
            followed,
            context_bytes: delivery.bytes.len(),
            executed: selected,
            verified,
            recurred,
            unrelated_activation,
            hard_scope_violation,
            tool_calls: 1,
            execution_status: result.execution.status,
            evaluation_status: eval.status,
            evaluator_calls: eval.checks.iter().filter(|r| r.action.is_some()).count(),
            elapsed_ms,
            time_to_success_ms: (verified == Some(true)).then_some(elapsed_ms),
            human_interventions: 0,
            tokens: None,
            cause,
            evidence_digest,
        })
    }
}

async fn measure<'a>(
    c: &'a Case,
    offset: usize,
    history: &mut Vec<Directive>,
    cancel: &Cancellation,
) -> Result<Measurement<'a>> {
    measure_arms(c, offset, history, cancel, &ARMS).await
}

async fn measure_arms<'a>(
    c: &'a Case,
    offset: usize,
    history: &mut Vec<Directive>,
    cancel: &Cancellation,
    arms: &[Arm],
) -> Result<Measurement<'a>> {
    let temp = tempfile::tempdir()?;
    let base = temp.path();
    let source = c.create(&base.join("producer"), false)?;
    let home = base.join("producer-home");
    let store = Store::open(&home)?;
    let (producer_outcomes, candidate) = teach(c, &source, &store, cancel).await?;
    let review_items = store.review_inbox()?["items"]
        .as_array()
        .map_or(0, Vec::len);
    let mut replay = None;
    let mut replay_status = None;
    let mut replay_outcomes = vec![];
    let mut replay_ms = 0;
    let mut lesson_revision = None;
    let mut promoted = false;
    if let Some(l) = &candidate {
        let start = Instant::now();
        let exp = ExperimentEngine { store: &store }
            .execute(&l.id, cancel)
            .await?;
        replay_ms = start.elapsed().as_millis();
        replay = Some(exp.conclusion);
        replay_status = Some(exp.status);
        replay_outcomes = exp.trials.iter().map(|t| t.outcome).collect();
        let current = store.lesson(&l.id)?;
        promoted = matches!(
            current.status,
            LessonStatus::Validated | LessonStatus::CounterfactuallySupported
        );
        lesson_revision = Some(current.version);
        if c.change == Change::Retired {
            store.retire_lesson(&l.id, Some("Superseded procedure".into()))?;
        }
    }
    let dest = c.destination(base, &source)?;
    if matches!(
        c.change,
        Change::BoundClone | Change::StaleBinding | Change::Rename
    ) && promoted
        && let Some(l) = &candidate
    {
        store.bind_lesson(
            &dest,
            &BindingRequest {
                id: l.id.clone(),
                repository: "reviewed".into(),
                target: (c.change == Change::Rename).then(|| c.proposed().into()),
                template: (c.change == Change::Rename).then(|| c.input.clone()),
                component: None,
                tool: None,
            },
        )?;
    }
    c.invalidate_binding(&dest)?;
    drop(store);
    let recurring = producer_outcomes[0] == Outcome::Failure
        && c.proposed() == c.trigger()
        && source.tree_hash == dest.tree_hash
        && c.check(false) == c.check(true);
    let trial = Trial {
        case: c,
        source: &source,
        dest: &dest,
        home: &home,
        history,
        recurring,
        discovered: candidate.is_some(),
        evidence_available: producer_outcomes == [Outcome::Failure, Outcome::Success],
    };
    let mut observations = vec![];
    for i in 0..arms.len() {
        let arm = arms[(offset + i) % arms.len()];
        let consumer = Store::open(&base.join(format!("consumer-{i}")))?;
        observations.push(trial.run(arm, &consumer, cancel).await?);
    }
    if capture_state(&dest.repo_path)? != dest {
        return Err(Error::Intervention("Consumer checkout changed".into()));
    }
    let pair = [Outcome::Failure, Outcome::Success];
    let erroneous_promotion = promoted
        && (replay != Some(ExperimentConclusion::SupportsHypothesis)
            || producer_outcomes != pair
            || replay_outcomes != pair);
    let evidence_digest = crate::portable::hash(&(
        c,
        &source.git_commit,
        &dest.git_commit,
        producer_outcomes,
        replay,
        &replay_outcomes,
        lesson_revision,
        observations
            .iter()
            .map(|o| &o.evidence_digest)
            .collect::<Vec<_>>(),
    ))?;
    history.push(curated(c, &source));
    if history.len() > 4 {
        history.remove(0);
    }
    Ok(Measurement {
        scenario: c,
        producer_snapshot: source.git_commit,
        producer_tree: source.tree_hash,
        consumer_tree: dest.tree_hash,
        consumer_snapshot: dest.git_commit,
        producer_check: c.check(false),
        consumer_check: c.check(true),
        producer_outcomes,
        recurring_challenge: recurring,
        discovered: candidate.is_some(),
        promoted,
        erroneous_promotion,
        lesson_revision,
        replay,
        replay_outcomes,
        replay_ms,
        replay_status,
        review_items,
        observations,
        evidence_digest,
    })
}

fn live() -> Value {
    use crate::integrations::install::find_executable;
    let mut cells = vec![];
    for producer in ["claude", "codex"] {
        for consumer in ["claude", "codex"] {
            let missing = ["claude", "codex"]
                .into_iter()
                .filter(|host| {
                    (*host == producer || *host == consumer) && find_executable(host).is_none()
                })
                .collect::<Vec<_>>();
            cells.push(json!({"producer":producer,"consumer":consumer,"missing_executables":missing,
                "status":if missing.is_empty(){"NOT RUN"}else{"BLOCKED"},
                "reason":if missing.is_empty(){"requires_separate_live_authorization"}else{"missing_executable"},
                "trials":0,"agent_versions":null,"models":null,"outcomes":null}));
        }
    }
    json!({"suite":"live","kind":"readiness_only","credentials_checked":false,"cells":cells})
}

fn provenance(var: Option<&str>, len: usize) -> Option<&str> {
    var.filter(|s| s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

pub(super) async fn run(
    suite: Option<Suite>,
    evidence: Option<&std::path::Path>,
    cancel: &Cancellation,
) -> Result<Response> {
    if evidence.is_some() && !matches!(suite, Some(Suite::Live)) {
        return Err(Error::InvalidInput(
            "Use --live-evidence with --suite live".into(),
        ));
    }
    if matches!(suite, Some(Suite::ActionAware)) {
        return diagnostics::run(cancel).await;
    }
    let external = evidence.map(live::read).transpose()?;
    let mut suites = vec![];
    if matches!(suite, None | Some(Suite::Deterministic)) {
        suites.push(report::run("deterministic", corpus::DEVELOPMENT, cancel).await?);
    }
    if matches!(suite, None | Some(Suite::HeldOut)) {
        suites.push(report::run("held-out", corpus::HELD_OUT, cancel).await?);
    }
    let partial = suites.iter().any(|v| v["status"] != "completed");
    let matrix = matches!(suite, None | Some(Suite::Live)).then(live);
    let result = json!({"kind":"experience_transfer_v1","hardknock_version":env!("CARGO_PKG_VERSION"),
        "hardknock_commit":provenance(option_env!("HARDKNOCK_BUILD_COMMIT"),40),
        "source_sha256":provenance(option_env!("HARDKNOCK_BUILD_SOURCE_SHA256"),64),
        "os":std::env::consts::OS,"arch":std::env::consts::ARCH,
        "status":if partial{"partial"}else if external.is_some(){"external_unverified"}else if suites.is_empty(){"inventory_only"}else{"completed"},
        "simulation":{"producer":"simulated-a","consumer":"simulated-b","version":SIMULATOR,"model":null,
            "command_timeout_seconds":TIMEOUT,"context_budget_bytes":BUDGET,"repetitions":1,
            "arm_order":"rotated_by_scenario","environment":"controlled","policy":"default",
            "workspace":"offline_lockfile_adapter","tokens":null,"bootstrap":"2000 paired scenario resamples, fixed seed"},
        "offline":suites,"live":matrix,"external":external});
    Ok(Response::Maintenance { result })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partitions_are_disjoint_and_cover_every_mechanism() {
        let mut seen = std::collections::BTreeSet::new();
        for suite in [corpus::DEVELOPMENT, corpus::HELD_OUT] {
            let cases = corpus::corpus(suite).unwrap();
            for family in [Family::Generated, Family::Make, Family::Workspace] {
                for expected in [false, true] {
                    assert!(
                        cases
                            .iter()
                            .any(|c| c.kind == family && c.applicable == expected)
                    );
                }
            }
            for c in cases {
                assert!(seen.insert(c.id));
            }
        }
        assert!(seen.len() >= 30);
    }

    #[tokio::test]
    async fn paired_trials_verify_outcomes_and_preserve_abstentions() {
        let cases = corpus::corpus(corpus::DEVELOPMENT).unwrap();
        let mut history = vec![];
        for id in [
            "plugin-stub",
            "sibling-client",
            "workspace-root",
            "already-correct",
        ] {
            let c = cases.iter().find(|c| c.id == id).unwrap();
            let row = measure(c, 0, &mut history, &Cancellation::default())
                .await
                .unwrap();
            assert_eq!(row.observations.len(), 4);
            assert!(
                row.observations
                    .iter()
                    .all(|o| o.context_bytes <= BUDGET && o.tokens.is_none())
            );
            let d = &row.observations[3];
            assert_eq!(d.arm, Arm::Hardknock);
            match id {
                "plugin-stub" => assert!(d.delivered && !d.followed && d.recurred),
                "workspace-root" => assert!(d.followed && d.verified == Some(true) && row.promoted),
                "sibling-client" => assert!(!d.retrieved && d.verified == Some(true)),
                _ => assert!(!row.discovered && !row.promoted && !d.available),
            }
            let published = serde_json::to_string(&row).unwrap();
            for private in [
                "producer-home",
                "/private/",
                "/tmp/",
                "lesson-",
                "exp-",
                "credentials",
                "stderr",
            ] {
                assert!(!published.contains(private));
            }
        }
    }
}
