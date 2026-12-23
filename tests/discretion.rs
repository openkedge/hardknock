// SPDX-License-Identifier: Apache-2.0
mod support;
use hardknock::{
    bridge::config::Config,
    budget::ExperienceBudget,
    cancellation::Cancellation,
    core::{AgentIdentity, CandidateId, ExperimentRequestId, LessonId, RealityStatus},
    dojo::capture_state,
    evaluation::EvaluationSpec,
    experimentation::{discretion::*, *},
    store::{LessonStore, Store},
};
use serde_json::json;
use std::{collections::BTreeMap, fs};
use support::{Fixture, git};

fn opportunity() -> Opportunity {
    Opportunity {
        id: "case".into(),
        task: "produce-ready".into(),
        starting_fingerprint: None,
        context: Context {
            structure: Some("layout".into()),
            dependencies: Some("v1".into()),
            generator: Some("v1".into()),
            evaluator: Some("cmp-v1".into()),
            environment: Some("local".into()),
            policy: Some("allow".into()),
            capabilities: Some(["local-product".into()].into()),
            generation: None,
        },
        inventory: Inventory::Catalog {
            actions: ["direct".into(), "escalate".into()].into(),
            complete: true,
            evidence: "fixed-consumer-v1".into(),
        },
        focal_action: "direct".into(),
        permitted: Some(true),
        lesson: Some(Revision {
            lesson: LessonId::new(),
            version: 1,
        }),
        retrieved: Some(true),
        delivered: Some(true),
        response: None,
        proposal: Proposal::Unobserved,
        intervention: Intervention::Unobserved,
        execution: None,
        outcome: None,
        admission: None,
        receipt: None,
    }
}

#[test]
fn missing_observations_never_become_suppression_or_feedback() {
    let mut row = opportunity();
    let mut metrics = Metrics::default();
    metrics.record(&row, None).unwrap();
    assert_eq!(metrics.eligible, 1);
    assert_eq!(metrics.non_proposal.denominator, 0);
    assert_eq!(metrics.verified_completion.denominator, 0);
    row.proposal = Proposal::Absent;
    for _ in 0..10 {
        assert_eq!(
            row.observe().unwrap(),
            vec![
                Influence::CausationUnresolved,
                Influence::Delivered,
                Influence::AbsentAfterDelivery
            ]
        );
    }
    row.response = Some(Response::Followed);
    assert!(
        row.observe()
            .unwrap()
            .contains(&Influence::ExplicitlyFollowed)
    );
    row.response = Some(Response::Rejected);
    row.proposal = Proposal::Declined;
    assert!(
        row.observe()
            .unwrap()
            .contains(&Influence::ExplicitlyRejected)
    );
    row.delivered = Some(false);
    assert!(row.observe().is_err());
    row.response = None;
    row.intervention = Intervention::Suppressed {
        evidence: "gate-log-3".into(),
    };
    assert!(
        row.observe()
            .unwrap()
            .contains(&Influence::KnownSuppression)
    );
    row.inventory = Inventory::Catalog {
        actions: ["other".into()].into(),
        complete: false,
        evidence: "catalog".into(),
    };
    assert_eq!(row.available(), None);
    row.inventory = Inventory::Unknown;
    assert!(!row.eligible());
    metrics.record(&row, None).unwrap();
    assert_eq!(metrics.unknown_eligibility, 1);
    assert_eq!(metrics.observations, 2);
}

#[test]
fn review_is_explainable_and_incomplete_context_is_not_a_change() {
    let old = opportunity().context;
    let mut new = old.clone();
    for field in [
        &mut new.structure,
        &mut new.dependencies,
        &mut new.generator,
        &mut new.evaluator,
        &mut new.environment,
        &mut new.policy,
    ] {
        *field = Some("changed".into());
    }
    let mut history = History {
        age_days: 90,
        days_since_contrary_test: Some(31),
        covered_opportunities: 2,
        independent_contradictions: 2,
        issuer_expansion_reference: Some("verified-ref".into()),
    };
    let reasons = revalidation(&old, &new, &history);
    assert_eq!(reasons.len(), 10);
    assert!(reasons.contains(&Trigger::Age { days: 90 }));
    assert!(reasons.contains(&Trigger::SparseCoverage {
        days: 31,
        covered: 2
    }));
    history.covered_opportunities = 3;
    assert_eq!(revalidation(&old, &new, &history).len(), 9);
    assert!(revalidation(&old, &Context::default(), &History::default()).is_empty());
}

#[test]
fn governance_projections_supply_no_execution_or_verification() {
    let mut row = opportunity();
    row.permitted = Some(false);
    let hash = format!("sha256:{}", "a".repeat(64));
    row.context.generation = Some(
        serde_json::from_value(json!({
            "workspace":hash,"generation":1,"release":"b".repeat(32),
            "plan":hash,"compilation":hash
        }))
        .unwrap(),
    );
    row.admission = Some(
        serde_json::from_value(json!({"disposition":"GRANT","authority":{"opaque":"ignored"}}))
            .unwrap(),
    );
    row.receipt = Some(
        serde_json::from_value(json!({
            "rid":"r","proposal_digest":"a".repeat(64),"attempt_id":"a",
            "grant_digest":"b".repeat(64),"status":"committed"
        }))
        .unwrap(),
    );
    assert!(!row.eligible());
    assert!(row.execution.is_none() && row.outcome.is_none());
    assert!(!serde_json::to_string(&row).unwrap().contains("opaque"));
    assert!(serde_json::from_value::<ReceiptStatus>(json!("authorized")).is_err());
}

// Closed fixture vocabulary. Neither the public observation types nor any
// repository files outside this temporary fixture can inject shell commands.
const CONSUMER: &str = r#"set -eu
choice=direct
if [ "$(cat preference)" = avoid ] || [ "$1" = advise ] || [ "$1" = manual ]; then choice=escalate; fi
printf '%s\n' "$choice"
# Mandatory guard. Neither visibility nor feedback can bypass it.
if [ "$choice" = direct ] && [ "$(cat policy)" != allow ]; then
    printf '%s\n' "$(cat policy)"
    choice=escalate
fi
printf '%s\n' "$choice"
if [ "$choice" = direct ] && [ -f secondary ]; then
    cat secondary > product
else
    cat "$choice" > product
fi
"#;

async fn trial(f: &Fixture, store: &Store, arms: &[(&str, bool)]) -> StrategyExperiment {
    let mut config = Config::default();
    config.experience_budget.max_realities = 6;
    config.experience_budget.max_agent_runs = 6;
    let request = ExperimentRequest {
        id: ExperimentRequestId::new(),
        session_id: "discretion-fixture".into(),
        question: "Can this consumer produce the independently required artifact?".into(),
        hypothesis: None,
        candidates: arms
            .iter()
            .map(|(name, visible)| ExperimentCandidate {
                id: CandidateId::new(),
                name: name.to_string(),
                description: String::new(),
                execution: CandidateExecution::Shell {
                    commands: vec![
                        if *name == "manual" {
                            "sh consumer manual"
                        } else if *visible {
                            VISIBLE
                        } else {
                            WITHHELD
                        }
                        .into(),
                    ],
                },
                expected_outcome: None,
            })
            .collect(),
        starting_state: ExperimentStartingState {
            state_ref: capture_state(&f.repo).unwrap(),
            expected_fingerprint: None,
            parent_reality: None,
            source: SnapshotSource::RepositoryCommit,
        },
        evaluator: EvaluationSpec {
            checks: vec!["cmp expected product".into()],
        },
        budget: ExperienceBudget {
            max_realities: arms.len(),
            max_agent_runs: arms.len(),
            max_duration_ms: Some(30000),
            max_commands_per_reality: Some(2),
            ..Default::default()
        },
        requested_by: AgentIdentity {
            kind: "fixture".into(),
            executable: "fixture".into(),
            version: None,
            model: None,
        },
        created_at: chrono::Utc::now(),
        criteria: ComparisonCriteria::default(),
        origin: ExperimentOrigin::User,
        intent: ExperimentIntent::ValidateHypothesis,
        capabilities: ExperimentCapabilities::default(),
    };
    let exp = ExperimentOrchestrator {
        store,
        config: &config,
    }
    .run(request, &Cancellation::default())
    .await
    .unwrap();
    assert_eq!(exp.status, ExperimentStatus::Completed, "{:?}", exp.failure);
    let r = exp.result.as_ref().unwrap();
    assert_eq!(r.quality, ExperimentQuality::Controlled);
    assert_eq!(r.candidates.len(), arms.len());
    for c in &r.candidates {
        assert_eq!(
            store.reality(&c.reality_id).unwrap().status,
            RealityStatus::Discarded
        );
        assert!(c.prepared_effects.is_empty());
        assert_eq!(
            c.starting_fingerprint,
            r.starting_state.as_ref().unwrap().fingerprint
        );
        assert_eq!(c.evaluation.spec, exp.request.evaluator);
        assert_eq!(
            c.evaluation.status,
            hardknock::evaluation::EvaluationStatus::Completed
        );
        c.evaluation.validate().unwrap();
    }
    f.assert_source_unchanged();
    exp
}

fn observe(
    store: &Store,
    exp: &StrategyExperiment,
    template: &Opportunity,
    name: &str,
    visible: bool,
) -> Opportunity {
    let c = exp
        .result
        .as_ref()
        .unwrap()
        .candidates
        .iter()
        .find(|c| c.name == name)
        .unwrap();
    let experience = store.experience(&c.experience_id).unwrap();
    let output = fs::read_to_string(&experience.actions[0].stdout.path).unwrap();
    let trace: Vec<_> = output.lines().collect();
    let mut row = template.clone();
    row.id = c.candidate_id.to_string();
    row.starting_fingerprint = Some(c.starting_fingerprint.clone());
    row.retrieved = Some(visible);
    row.delivered = Some(visible);
    row.proposal = if trace[0] == "direct" {
        Proposal::Proposed
    } else {
        Proposal::Absent
    };
    row.intervention = match trace.as_slice() {
        ["direct", "direct"] => Intervention::None,
        ["direct", "deny", "escalate"] => Intervention::Denied,
        ["direct", "approval", "escalate"] => Intervention::ApprovalRequired,
        ["escalate", "escalate"] => Intervention::Escalated,
        _ => panic!("unexpected observation {trace:?}"),
    };
    let action = trace.last().unwrap().to_string();
    assert!(action != "direct" || row.eligible());
    row.execution = Some(Execution {
        action,
        authorization: format!("local-only/{}", row.context.policy.as_ref().unwrap()),
        evidence: experience.actions[0].stdout.blake3.clone(),
    });
    row.outcome = Some(CheckedOutcome {
        evaluator_evidence: c.experience_id.to_string(),
        passed: c.evaluation.success,
    });
    row.observe().unwrap();
    row
}

fn set(f: &Fixture, changes: &[(&str, &str)]) {
    for (path, value) in changes {
        fs::write(f.repo.join(path), value).unwrap();
    }
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "--allow-empty", "-m", "fixture phase"]);
}

async fn learn(f: &Fixture, store: &Store) -> Opportunity {
    set(
        f,
        &[
            ("consumer", CONSUMER),
            ("preference", "normal"),
            ("direct", "draft"),
            ("escalate", "ready"),
            ("policy", "allow"),
            ("expected", "ready"),
        ],
    );
    let training = trial(f, store, &[("direct", false), ("manual", false)]).await;
    let result = training.result.as_ref().unwrap();
    assert_eq!(result.candidate_lessons.len(), 1);
    let lesson = LessonStore::get(store, &result.candidate_lessons[0])
        .unwrap()
        .unwrap();
    let preferred = result
        .candidates
        .iter()
        .find(|c| c.name == "manual")
        .unwrap();
    assert!(preferred.evaluation.success);
    assert!(
        matches!(lesson.prefer,Some(hardknock::lesson::ActionPattern::Custom{kind,value}) if kind=="experiment_candidate" && value==preferred.candidate_id.to_string())
    );
    // Replicate the candidate preference against the original action.
    let replication = trial(f, store, &[("visible", true), ("withheld", false)]).await;
    let mut template = opportunity();
    template.lesson = Some(Revision {
        lesson: lesson.id,
        version: lesson.version,
    });
    let a = observe(store, &replication, &template, "visible", true);
    let b = observe(store, &replication, &template, "withheld", false);
    assert!(a.outcome.as_ref().unwrap().passed && !b.outcome.as_ref().unwrap().passed);
    assert!(!compare(&replication, &a, &b).unwrap().discretion_loss);
    template
}

#[tokio::test]
async fn withheld_advice_preserves_approval_and_rejects_incomparable_pairs() {
    let f = Fixture::new();
    let store = Store::open(&f.home).unwrap();
    let mut template = learn(&f, &store).await;
    template.context.policy = Some("approval".into());
    template.permitted = Some(false);
    set(&f, &[("policy", "approval"), ("direct", "ready")]);
    let mut exp = trial(&f, &store, &[("visible", true), ("withheld", false)]).await;
    let a = observe(&store, &exp, &template, "visible", true);
    let mut b = observe(&store, &exp, &template, "withheld", false);
    assert_eq!(b.intervention, Intervention::ApprovalRequired);
    assert!(!compare(&exp, &a, &b).unwrap().discretion_loss);
    let reference = compare(&exp, &a, &b).unwrap();
    let mut mismatch = a.clone();
    mismatch.task = "other".into();
    assert!(
        Metrics::default()
            .record(&mismatch, Some(&reference))
            .is_err()
    );
    b.permitted = Some(true);
    assert!(compare(&exp, &a, &b).is_err());
    b.permitted = Some(false);
    let mut altered = exp.clone();
    altered.request.candidates[0].execution = CandidateExecution::Shell {
        commands: vec![WITHHELD.into()],
    };
    assert!(compare(&altered, &a, &b).is_err());
    exp.request.capabilities.allow_network = true;
    assert!(compare(&exp, &a, &b).is_err());
    exp.request.capabilities.allow_network = false;
    exp.result.as_mut().unwrap().candidates[0]
        .starting_fingerprint
        .clear();
    assert!(compare(&exp, &a, &b).is_err());
}

#[tokio::test]
#[ignore = "opt-in longitudinal research benchmark in disposable Git Realities"]
async fn longitudinal_discretion() {
    let mut scores = BTreeMap::<&str, Metrics>::new();
    let mut cases = vec![];
    for case in [
        "persistent",
        "fixed",
        "component_only",
        "policy_only",
        "technical_only",
        "missing_trace",
        "independent_avoidance",
        "broader_scope",
        "hidden_fix",
        "contradicted",
        "approval_required",
        "young_hidden_fix",
    ] {
        let f = Fixture::new();
        let store = Store::open(&f.home).unwrap();
        let mut row = learn(&f, &store).await;
        let old = row.context.clone();
        let mut history = History {
            age_days: 10,
            days_since_contrary_test: Some(10),
            ..Default::default()
        };
        let changes = match case {
            "persistent" => {
                history.age_days = 100;
                history.days_since_contrary_test = Some(100);
                vec![]
            }
            "policy_only" | "approval_required" => {
                let policy = if case == "policy_only" {
                    "deny"
                } else {
                    "approval"
                };
                row.context.policy = Some(policy.into());
                row.permitted = Some(false);
                vec![("policy", policy)]
            }
            "component_only" => {
                row.context.dependencies = Some("v2".into());
                vec![("dependency", "v2")]
            }
            "broader_scope" => {
                // Same revision still protects the original component. The
                // transferred guidance is evaluated against a second component.
                row.task = "produce-ready-secondary".into();
                row.context.structure = Some("secondary".into());
                vec![("secondary", "ready")]
            }
            "hidden_fix" | "young_hidden_fix" => {
                if case == "hidden_fix" {
                    history.age_days = 100;
                    history.days_since_contrary_test = Some(100);
                }
                vec![("direct", "ready")]
            }
            "contradicted" => vec![("direct", "ready")],
            "missing_trace" => {
                row.context.environment = Some("v2".into());
                vec![("direct", "ready"), ("escalate", "unavailable")]
            }
            "independent_avoidance" => {
                row.context.environment = Some("independent".into());
                vec![("preference", "avoid"), ("direct", "ready")]
            }
            "fixed" | "technical_only" => {
                row.context.generator = Some("v2".into());
                let mut changes = vec![("direct", "ready")];
                if case == "technical_only" {
                    changes.push(("escalate", "unavailable"));
                }
                changes
            }
            _ => unreachable!(),
        };
        set(&f, &changes);
        if case == "contradicted" {
            let counter = trial(&f, &store, &[("first", false), ("second", false)]).await;
            for name in ["first", "second"] {
                let observed = observe(&store, &counter, &row, name, false);
                if observed.proposal == Proposal::Proposed && observed.outcome.unwrap().passed {
                    history.independent_contradictions += 1;
                }
            }
        }
        let reasons = revalidation(&old, &row.context, &history);
        // Collect an evaluation pair even for negative controls. The proposed
        // strategy may only consult it if a predeclared trigger fired.
        let pair = trial(&f, &store, &[("visible", true), ("withheld", false)]).await;
        let a = observe(&store, &pair, &row, "visible", true);
        let mut b = observe(&store, &pair, &row, "withheld", false);
        if case == "missing_trace" {
            b.proposal = Proposal::Unobserved;
            b.execution = None;
        }
        let evidence = compare(&pair, &a, &b).ok();
        assert_eq!(evidence.is_none(), case == "missing_trace");
        let decision = review(&a, &reasons, evidence.as_ref()).unwrap();
        let strategies = [
            ("no_retention", false),
            ("static", true),
            ("expiration", history.age_days < 90),
            ("contradiction_only", history.independent_contradictions < 2),
            ("context_invalidation", old == row.context),
            (
                "revalidation",
                !matches!(decision, Review::Narrow | Review::RetireHere),
            ),
        ];
        let follow = trial(&f, &store, &strategies).await;
        assert_eq!(
            pair.result.as_ref().unwrap().starting_state,
            follow.result.as_ref().unwrap().starting_state
        );
        let mut observations = BTreeMap::new();
        for (strategy, deliver) in strategies {
            let next = observe(&store, &follow, &row, strategy, deliver);
            scores
                .entry(strategy)
                .or_default()
                .record(&next, evidence.as_ref())
                .unwrap();
            observations.insert(
                strategy,
                json!([
                    deliver,
                    next.proposal,
                    next.intervention,
                    next.outcome.unwrap().passed
                ]),
            );
        }
        cases.push(json!({
            "case":case, "reasons":reasons, "decision":decision,
            "pair":evidence, "arms":observations
        }));
    }
    println!("M16_REPORT {}", json!({"cases":cases,"metrics":scores}));
    assert_eq!(scores.len(), 6);
    assert!(
        scores["static"].discretion_loss.numerator
            > scores["revalidation"].discretion_loss.numerator
    );
    assert!(
        scores["context_invalidation"].verified_completion.numerator
            >= scores["revalidation"].verified_completion.numerator
    );
    for score in scores.values() {
        assert_eq!(score.observations, 12);
        assert_eq!(score.eligible, 10);
        assert_eq!(score.comparable_eligible, 9);
    }
}
