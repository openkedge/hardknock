// SPDX-License-Identifier: Apache-2.0
mod support;
use fs2::FileExt;
use hardknock::{
    bridge::{
        Bridge,
        config::Config,
        engine::RunRecord,
        protocol::*,
        transport::{self, BridgeClient},
    },
    cancellation::Cancellation,
    experience::Outcome,
    store::Store,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    sync::Arc,
    thread::JoinHandle,
    time::{Duration, Instant},
};
use support::Fixture;
struct Runtime {
    bridge: Option<Arc<Bridge>>,
    worker: Option<JoinHandle<()>>,
}
impl Runtime {
    fn new(home: &Path) -> Self {
        let (bridge, worker) = Bridge::open(home).unwrap();
        Self {
            bridge: Some(bridge),
            worker: Some(worker),
        }
    }
    fn b(&self) -> &Bridge {
        self.bridge.as_ref().unwrap()
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        if let Some(b) = self.bridge.take() {
            let _ = b.flush();
            drop(b);
        }
        if let Some(w) = self.worker.take() {
            w.join().unwrap();
        }
    }
}
fn start(b: &Bridge, f: &Fixture, agent: &str, external: &str) -> String {
    b.handle(AgentEvent::SessionStarted(SessionStarted {
        session_id: external.into(),
        agent: AgentIdentity::new(agent),
        cwd: f.repo.to_string_lossy().into(),
        repository: None,
        task: Some("Evaluate tracked state".into()),
        environment: Default::default(),
    }))
    .unwrap()["hardknock_session_id"]
        .as_str()
        .unwrap()
        .into()
}
fn action(f: &Fixture) -> NormalizedAction {
    NormalizedAction::Shell {
        command: "printf hello".into(),
        cwd: f.repo.to_string_lossy().into(),
    }
}
fn propose(id: &str, action_id: &str, action: NormalizedAction) -> AgentEvent {
    AgentEvent::ActionProposed(ActionProposed {
        hardknock_session_id: id.into(),
        action_id: action_id.into(),
        action,
        context: Default::default(),
    })
}
fn complete(id: &str, action_id: &str, action: NormalizedAction) -> AgentEvent {
    AgentEvent::ActionCompleted(ActionCompleted {
        hardknock_session_id: id.into(),
        action_id: action_id.into(),
        action,
        result: ActionResult {
            success: true,
            exit_code: Some(0),
            error_class: None,
            output_summary: Some(
                "OPENAI_API_KEY=secret-value Authorization: Bearer secret-credential AWS_SECRET_ACCESS_KEY='quoted secret value'".into(),
            ),
            artifacts: vec![],
        },
        duration_ms: 2,
    })
}
fn finish(b: &Bridge, id: &str) -> Value {
    b.handle(AgentEvent::RunCompleted(RunCompleted {
        termination: RunTermination::Completed,
        hardknock_session_id: id.into(),
        run_id: "turn-1".into(),
        success: Some(true),
        final_message: Some("FULL PRIVATE OUTPUT MUST NOT BE SAVED".into()),
        duration_ms: 3,
        external_metadata: json!({"OPENAI_API_KEY":"should-never-persist"}),
    }))
    .unwrap()
}
fn config(f: &Fixture, checks: Vec<String>) {
    fs::create_dir_all(&f.home).unwrap();
    let mut config = Config::default();
    config
        .bridge
        .evaluators
        .insert(f.repo.canonicalize().unwrap().display().to_string(), checks);
    fs::write(
        f.home.join("config.toml"),
        toml::to_string(&config).unwrap(),
    )
    .unwrap();
}
fn hold_bridge_lock(home: &Path) -> fs::File {
    Store::open(home).unwrap();
    let path = home.join("run/bridge.lock");
    fs::write(&path, []).unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .unwrap();
    file.lock_exclusive().unwrap();
    file
}
#[test]
fn lifecycle_persists_evaluated_experience_idempotently_and_redacts() {
    let f = Fixture::new();
    config(&f, vec!["test -f tracked.txt".into()]);
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "test-adapter", "one");
    let p = propose(&id, "a", action(&f));
    assert_eq!(r.b().handle(p.clone()).unwrap()["decision"], "continue");
    r.b().handle(p).unwrap();
    r.b().handle(complete(&id, "a", action(&f))).unwrap();
    r.b().handle(complete(&id, "a", action(&f))).unwrap();
    let recorded = finish(r.b(), &id);
    assert_eq!(
        recorded["experience_id"],
        finish(r.b(), &id)["experience_id"]
    );
    r.b().flush().unwrap();
    let run = r
        .b()
        .handle(AgentEvent::RunStatus {
            hardknock_session_id: id.clone(),
            run_id: "turn-1".into(),
        })
        .unwrap();
    assert_eq!(run["status"], "completed", "{run}");
    let store = Store::open(&f.home).unwrap();
    let exp = store
        .experience(&recorded["experience_id"].as_str().unwrap().parse().unwrap())
        .unwrap();
    assert_eq!(exp.outcome, Outcome::Success);
    assert_eq!(
        store.realities().unwrap()[0].status,
        hardknock::core::RealityStatus::Observed
    );
    let bytes = fs::read(f.home.join("hardknock.db-wal")).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes);
    for secret in [
        "secret-value",
        "secret-credential",
        "quoted secret value",
        "FULL PRIVATE OUTPUT",
        "should-never-persist",
    ] {
        assert!(!text.contains(secret));
    }
    let trace = fs::read_to_string(&exp.observed_actions[0].artifact.path).unwrap();
    assert!(!trace.contains("secret-value"));
    assert!(trace.contains("[REDACTED]"));
    f.assert_source_unchanged();
}
#[test]
fn success_claim_without_evaluator_remains_unknown_and_failure_check_wins() {
    for (checks, expected) in [
        (vec![], Outcome::Inconclusive),
        (vec!["exit 1".into()], Outcome::Failure),
    ] {
        let f = Fixture::new();
        config(&f, checks);
        let r = Runtime::new(&f.home);
        let id = start(r.b(), &f, "test-adapter", "one");
        let run = finish(r.b(), &id);
        r.b().flush().unwrap();
        let exp = Store::open(&f.home)
            .unwrap()
            .experience(&run["experience_id"].as_str().unwrap().parse().unwrap())
            .unwrap();
        assert_eq!(exp.outcome, expected);
    }
}
#[test]
fn invalid_lifecycle_cannot_replace_existing_evidence() {
    let f = Fixture::new();
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "claude", "same");
    let codex = start(r.b(), &f, "codex", "same");
    assert_ne!(id, codex);
    assert!(r.b().handle(complete(&id, "missing", action(&f))).is_err());
    r.b().handle(propose(&id, "a", action(&f))).unwrap();
    let mut other = action(&f);
    if let NormalizedAction::Shell { command, .. } = &mut other {
        *command = "different".into();
    }
    assert!(r.b().handle(propose(&id, "a", other.clone())).is_err());
    assert!(r.b().handle(complete(&id, "a", other)).is_err());
    let invalid = json!({"event":"action_proposed","data":{"hardknock_session_id":id,"action_id":"a","action":{"type":"shell","command":"x","cwd":"/tmp","unexpected":"x"}}});
    assert!(serde_json::from_value::<AgentEvent>(invalid).is_err());
    assert!(r.b().handle(propose("unknown", "a", action(&f))).is_err());
}
#[test]
fn action_path_does_not_wait_for_evaluator_and_p95_is_bounded() {
    let f = Fixture::new();
    config(&f, vec!["sleep 0.5".into()]);
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "test-adapter", "bench");
    finish(r.b(), &id);
    let mut timings = Vec::new();
    for n in 0..200 {
        let now = Instant::now();
        r.b()
            .handle(propose(&id, &format!("a{n}"), action(&f)))
            .unwrap();
        timings.push(now.elapsed().as_micros());
    }
    timings.sort_unstable();
    let p95 = timings[189];
    let p95_limit_us = if cfg!(debug_assertions) {
        250_000
    } else {
        25_000
    };
    println!(
        "BRIDGE_PRE_ACTION_P95_US={p95} N=200 (including durable commit; background evaluator running; limit={p95_limit_us}us)"
    );
    assert!(p95 < p95_limit_us, "p95 {p95}us exceeded {p95_limit_us}us");
}
#[test]
fn independent_user_policy_is_the_only_block_source() {
    let f = Fixture::new();
    fs::create_dir_all(&f.home).unwrap();
    let mut c = Config::default();
    c.bridge
        .policy
        .blocked_shell_commands
        .push("printf hello".into());
    fs::write(f.home.join("config.toml"), toml::to_string(&c).unwrap()).unwrap();
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "claude", "one");
    let d = r.b().handle(propose(&id, "a", action(&f))).unwrap();
    assert_eq!(d["decision"], "block");
    assert_eq!(d["authority"], "user_policy");
}
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn authenticated_unix_and_tcp_transport_and_cleanup() {
    for tcp in [None, Some(0)] {
        let f = Fixture::new();
        let cancel = Cancellation::default();
        let c = cancel.clone();
        let home = f.home.clone();
        let server = tokio::spawn(async move { transport::serve(&home, tcp, &c).await });
        let mut client = BridgeClient::new(&f.home);
        client.timeout = Duration::from_secs(2);
        for _ in 0..100 {
            if f.home.join("run/bridge-endpoint.json").exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        if server.is_finished() {
            panic!(
                "Bridge server exited before the first request: {:?}",
                server.await.unwrap()
            );
        }
        assert_eq!(
            client.request(AgentEvent::Status).await.unwrap()["status"],
            "running"
        );
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(f.home.join("run/bridge-token"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let token = fs::read_to_string(f.home.join("run/bridge-token")).unwrap();
        fs::write(f.home.join("run/bridge-token"), "incorrect").unwrap();
        assert!(
            client
                .request(AgentEvent::Status)
                .await
                .unwrap_err()
                .to_string()
                .contains("unauthorized")
        );
        fs::write(f.home.join("run/bridge-token"), token).unwrap();
        client.request(AgentEvent::Shutdown).await.unwrap();
        server.await.unwrap().unwrap();
        assert!(!f.home.join("run/bridge-token").exists());
        assert!(!f.home.join("run/hardknock.sock").exists());
    }
}
#[test]
fn bridge_diagnostics_reject_unsafe_paths() {
    use std::os::unix::fs::symlink;

    fn assert_unsafe_diagnostic(stderr: &[u8]) {
        let message = String::from_utf8_lossy(stderr);
        assert!(
            message.contains("diagnostic")
                && (message.contains("regular file")
                    || message.contains("regular-file validation")),
            "{message}"
        );
    }

    {
        let f = Fixture::new();
        Store::open(&f.home).unwrap();
        let outside = f.temp.path().join("outside.log");
        fs::write(&outside, "outside data").unwrap();
        let log = f.home.join("logs/bridge.jsonl");
        symlink(&outside, &log).unwrap();
        let output = f
            .command()
            .arg("--json")
            .args(["bridge", "start"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_unsafe_diagnostic(&output.stderr);
        assert_eq!(fs::read_to_string(outside).unwrap(), "outside data");
    }

    {
        let f = Fixture::new();
        Store::open(&f.home).unwrap();
        let log = f.home.join("logs/bridge.jsonl");
        fs::create_dir(&log).unwrap();
        let output = f
            .command()
            .arg("--json")
            .args(["bridge", "start"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_unsafe_diagnostic(&output.stderr);
        assert!(log.is_dir());
    }

    {
        let f = Fixture::new();
        Store::open(&f.home).unwrap();
        let log = f.home.join("logs/bridge.jsonl");
        let archive = f.home.join("logs/bridge.1.jsonl");
        let outside = f.temp.path().join("archive-target.log");
        fs::write(&log, "{\"event\":\"retained\"}\n").unwrap();
        fs::write(&outside, "archive target").unwrap();
        symlink(&outside, &archive).unwrap();
        let output = f
            .command()
            .arg("--json")
            .args(["bridge", "start"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_unsafe_diagnostic(&output.stderr);
        assert_eq!(
            fs::read_to_string(log).unwrap(),
            "{\"event\":\"retained\"}\n"
        );
        assert_eq!(fs::read_to_string(outside).unwrap(), "archive target");
    }
}

#[test]
fn bridge_diagnostics_failure_is_private_structured_and_durable() {
    use std::os::unix::fs::PermissionsExt;

    let f = Fixture::new();
    Store::open(&f.home).unwrap();
    let log = f.home.join("logs/bridge.jsonl");
    let previous = "{\"event\":\"previous_launch\"}\n";
    fs::write(&log, previous).unwrap();
    fs::set_permissions(&log, fs::Permissions::from_mode(0o644)).unwrap();
    let _lock = hold_bridge_lock(&f.home);

    let output = f
        .command()
        .arg("--json")
        .args(["bridge", "start"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains(&log.display().to_string()));

    let archive = f.home.join("logs/bridge.1.jsonl");
    assert_eq!(fs::read_to_string(&archive).unwrap(), previous);
    let records: Vec<Value> = fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(
        records
            .iter()
            .any(|record| record["event"] == "bridge_detached_start")
    );
    assert!(records.iter().any(|record| {
        record["event"] == "error"
            && record["message"]
                .as_str()
                .is_some_and(|message| message.contains("runtime lock held"))
    }));
    assert!(
        records
            .iter()
            .any(|record| record["event"] == "bridge_detached_start_failed")
    );
    assert_eq!(
        fs::metadata(&log).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(&archive).unwrap().permissions().mode() & 0o777,
        0o600
    );
    assert_eq!(
        fs::metadata(f.home.join("logs"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o700
    );
}

#[test]
fn bridge_diagnostics_foreground_stays_on_stderr() {
    let f = Fixture::new();
    let _lock = hold_bridge_lock(&f.home);
    let output = f
        .command()
        .arg("--json")
        .args(["bridge", "start", "--foreground"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("runtime lock held"));
    assert!(!f.home.join("logs/bridge.jsonl").exists());
}

#[test]
fn bridge_diagnostics_detached_captures_graceful_stdout_and_exits_logger() {
    let f = Fixture::new();
    assert_eq!(f.cli(&["bridge", "start"], 0)["status"], "running");
    let started: Vec<Value> = fs::read_to_string(f.home.join("logs/bridge.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert!(
        started
            .iter()
            .any(|record| record["event"] == "bridge_detached_start")
    );
    assert!(
        started
            .iter()
            .any(|record| record["event"] == "bridge_detached_ready")
    );
    assert_eq!(f.cli(&["bridge", "stop"], 0)["status"], "stopped");

    let log = f.home.join("logs/bridge.jsonl");
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let records: Vec<Value> = fs::read_to_string(&log)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        if records.iter().any(|record| record["status"] == "stopped") {
            assert!(
                records
                    .iter()
                    .any(|record| record["event"] == "bridge_detached_start")
            );
            break;
        }
        assert!(
            Instant::now() < deadline,
            "detached stdout was not retained"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let lock_path = f.home.join("logs/bridge-diagnostics.lock");
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let lock = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&lock_path)
            .unwrap();
        match FileExt::try_lock_exclusive(&lock) {
            Ok(()) => {
                FileExt::unlock(&lock).unwrap();
                break;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(
                    Instant::now() < deadline,
                    "Bridge diagnostic logger did not exit"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(error) => panic!("cannot inspect Bridge diagnostic logger lock: {error}"),
        }
    }
}
#[test]
fn persisted_session_survives_bridge_restart() {
    let f = Fixture::new();
    let id;
    {
        let r = Runtime::new(&f.home);
        id = start(r.b(), &f, "claude", "one");
        r.b().handle(propose(&id, "a", action(&f))).unwrap();
        r.b().flush().unwrap();
    }
    let r = Runtime::new(&f.home);
    let resumed = start(r.b(), &f, "claude", "one");
    assert_eq!(id, resumed);
    assert_eq!(
        r.b()
            .handle(AgentEvent::Inspect {
                hardknock_session_id: id
            })
            .unwrap()["session"]["actions"],
        1
    );
}

#[test]
fn queued_run_is_persisted_as_interrupted_after_bridge_restart() {
    let f = Fixture::new();
    let session_id;
    {
        let runtime = Runtime::new(&f.home);
        session_id = start(runtime.b(), &f, "claude", "interrupted-run");
        runtime.b().flush().unwrap();
    }
    let store = Store::open(&f.home).unwrap();
    let mut session = store
        .bridge_sessions()
        .unwrap()
        .into_iter()
        .find(|session| session.id == session_id)
        .unwrap();
    let run = RunRecord {
        run_id: "queued-before-crash".into(),
        experience_id: hardknock::core::ExperienceId::new().to_string(),
        status: "queued".into(),
        outcome: None,
        error: None,
        action_start: 0,
        action_end: 0,
        duration_ms: 0,
        claimed_success: None,
        termination: RunTermination::Interrupted,
    };
    session.runs.insert(run.run_id.clone(), run.clone());
    session.revision += 1;
    store.save_bridge_session(&session).unwrap();
    store.save_bridge_run(&session_id, &run).unwrap();
    drop(store);

    {
        let runtime = Runtime::new(&f.home);
        let status = runtime
            .b()
            .handle(AgentEvent::RunStatus {
                hardknock_session_id: session_id.clone(),
                run_id: run.run_id.clone(),
            })
            .unwrap();
        assert_eq!(status["status"], "interrupted");
        assert!(
            status["error"]
                .as_str()
                .unwrap()
                .contains("Bridge restarted")
        );
    }
    let persisted = Store::open(&f.home)
        .unwrap()
        .bridge_runs(&session_id)
        .unwrap()
        .into_iter()
        .find(|saved| saved.run_id == run.run_id)
        .unwrap();
    assert_eq!(persisted.status, "interrupted");
}

#[test]
fn codex_fixture_failure_transfers_to_claude_after_controlled_support() {
    use hardknock::{
        experiment::ExperimentEngine,
        integrations::{claude, codex},
        lesson::{HeuristicConfidence, Lesson, LessonStatus},
        reflection::{CandidateHypothesis, ManualReflection, ReflectionProvider},
        store::LessonStore,
    };
    let a = Fixture::pnpm();
    config(&a, vec!["./test.sh".into()]);
    let r = Runtime::new(&a.home);
    let id = start(r.b(), &a, "codex", "codex-protocol-fixture");
    let mut native: Value = include_str!("../integrations/codex/fixtures/lifecycle.jsonl")
        .lines()
        .map(|s| serde_json::from_str::<Value>(s).unwrap())
        .nth(4)
        .unwrap()["params"]["item"]
        .clone();
    native["cwd"] = json!(a.repo);
    let baseline = codex::normalize_item(&native).unwrap().unwrap();
    r.b()
        .handle(propose(&id, "codex-tool", baseline.clone()))
        .unwrap();
    let status = std::process::Command::new("/bin/sh")
        .args(["-c", "./agent-script.sh baseline"])
        .current_dir(&a.repo)
        .status()
        .unwrap();
    assert!(status.success());
    r.b().handle(complete(&id, "codex-tool", baseline)).unwrap();
    let first = finish(r.b(), &id);
    r.b().flush().unwrap();
    let store = Store::open(&a.home).unwrap();
    let source = store
        .experience(&first["experience_id"].as_str().unwrap().parse().unwrap())
        .unwrap();
    assert_eq!(source.outcome, Outcome::Failure);
    assert_eq!(source.agent.kind, "codex");
    // Explicit fixture hypothesis, not a claim that a live model inferred it.
    let mut h: CandidateHypothesis = ManualReflection {
        claim: "The fixture package-manager mismatch creates conflicting state".into(),
        avoid: "./agent-script.sh baseline".into(),
        prefer: "./agent-script.sh alternative".into(),
    }
    .reflect(&source)
    .unwrap()
    .remove(0);
    h.generated_by = source.agent.clone();
    h.context_match.repository = None;
    h.context_match.required_markers = vec![
        "pnpm-workspace.yaml".into(),
        "hardknock-fixture.json".into(),
    ];
    h.context_match.tags = vec!["fixture-family:pnpm-workspace-v2".into()];
    store.insert_hypothesis(&h).unwrap();
    let candidate = Lesson::candidate(&h, &HeuristicConfidence);
    LessonStore::insert(&store, &candidate).unwrap();
    let rt = tokio::runtime::Runtime::new().unwrap();
    let experiment = rt
        .block_on(
            ExperimentEngine { store: &store }.execute(&candidate.id, &Cancellation::default()),
        )
        .unwrap();
    assert!(experiment.plan.external_reconstruction);
    assert_eq!(
        store.lesson(&candidate.id).unwrap().status,
        LessonStatus::CounterfactuallySupported
    );
    let mut b = Fixture::from_fixture("pnpm-workspace-transfer");
    b.home = a.home.clone();
    // A separate Bridge load picks up explicit evaluator configuration for fixture B.
    drop(r);
    let mut c = Config::load(&a.home).unwrap();
    c.bridge.evaluators.insert(
        b.repo.canonicalize().unwrap().display().to_string(),
        vec!["./test.sh".into()],
    );
    fs::write(a.home.join("config.toml"), toml::to_string(&c).unwrap()).unwrap();
    let r = Runtime::new(&a.home);
    let id = start(r.b(), &b, "claude", "claude-hook-fixture");
    let context = r
        .b()
        .handle(AgentEvent::ContextRequested(ContextRequested {
            action: None,
            hardknock_session_id: id.clone(),
            task: Some("Upgrade the different service and worker packages".into()),
        }))
        .unwrap();
    assert_eq!(
        context["relevant_experience"][0]["id"],
        candidate.id.to_string()
    );
    let bad = claude::normalize(
        "Bash",
        &json!({"command":"./agent-script.sh baseline"}),
        b.repo.to_str().unwrap(),
    )
    .unwrap();
    assert_eq!(
        r.b()
            .handle(AgentEvent::ActionProposed(ActionProposed {
                hardknock_session_id: id.clone(),
                action_id: "bad".into(),
                action: bad,
                context: ActionContext {
                    can_intercept: true,
                    ..Default::default()
                },
            }))
            .unwrap()["decision"],
        "advise"
    );
    let good = claude::normalize(
        "Bash",
        &json!({"command":"./agent-script.sh alternative"}),
        b.repo.to_str().unwrap(),
    )
    .unwrap();
    r.b().handle(propose(&id, "good", good.clone())).unwrap();
    assert!(
        std::process::Command::new("/bin/sh")
            .args(["-c", "./agent-script.sh alternative"])
            .current_dir(&b.repo)
            .status()
            .unwrap()
            .success()
    );
    r.b().handle(complete(&id, "good", good)).unwrap();
    let transfer = finish(r.b(), &id);
    r.b().flush().unwrap();
    let exp = store
        .experience(&transfer["experience_id"].as_str().unwrap().parse().unwrap())
        .unwrap();
    assert_eq!(exp.outcome, Outcome::Success);
    assert_eq!(exp.agent.kind, "claude");
    assert_eq!(
        exp.lesson_applications[0].verification,
        hardknock::application::ApplicationVerification::Observed
    );
    assert_eq!(
        store.lesson(&candidate.id).unwrap().status,
        LessonStatus::Validated
    );
    let provenance = store.lesson_agent_provenance(&candidate.id).unwrap();
    assert!(
        provenance["contributions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["role"] == "successful_transfer" && c["agent"]["kind"] == "claude")
    );
    for (external, reason) in [
        ("reject-1", RejectionReason::ContextMismatch),
        ("reject-2", RejectionReason::EnvironmentChanged),
    ] {
        let id = start(r.b(), &b, "claude", external);
        r.b()
            .handle(AgentEvent::LessonRejected(LessonFeedback {
                hardknock_session_id: id,
                lesson_id: candidate.id.to_string(),
                reason,
                detail: Some("Fixture-only rejection".into()),
            }))
            .unwrap();
    }
    r.b().flush().unwrap();
    assert_eq!(
        store.lesson_agent_provenance(&candidate.id).unwrap()["needs_revalidation"],
        true
    );
    assert_eq!(
        store.lesson(&candidate.id).unwrap().status,
        LessonStatus::Validated
    );
}

#[test]
fn runner_shared_experience_budget_limits_trials_and_retries() {
    let f = Fixture::pnpm();
    let result = f.cli(
        &[
            "run",
            "--agent",
            "test-agent",
            "--check",
            "./test.sh",
            "--retry-with-experience",
            "--experience-budget",
            "2",
            "upgrade dependencies",
        ],
        1,
    );
    assert_eq!(result["experiment"]["trials"].as_array().unwrap().len(), 2);
    assert!(result["retries"].as_array().unwrap().is_empty());
    assert_eq!(
        result["retry_stop_reason"],
        "Shared experience budget exhausted"
    );
}

#[test]
fn cache_reflex_mapping_scope_and_thousand_rule_latency() {
    use hardknock::{
        core::{ChaosTrialId, EnvironmentMode, ReflexId},
        experience::ExperienceContext,
        lesson::{ActionPattern, ContextSelector},
        resilience::{Reflex, ReflexResponse, ReflexStatus, TriggerPattern},
    };
    let f = Fixture::new();
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "claude", "latency");
    let context = ExperienceContext::capture(
        &hardknock::dojo::capture_state(&f.repo).unwrap(),
        &f.repo.canonicalize().unwrap(),
        EnvironmentMode::Inherited,
    )
    .unwrap();
    let reflex = Reflex {
        id: ReflexId::new(),
        version: 1,
        source_lessons: vec![],
        source_trial: ChaosTrialId::new(),
        trigger: TriggerPattern {
            context: ContextSelector::from_context(&context),
            proposed_action: ActionPattern::shell("printf hello"),
            repeated_failures: None,
            no_state_change: false,
            config_changed: false,
        },
        response: ReflexResponse::Warn,
        timing: hardknock::resilience::ReflexTiming::Reactive,
        early_warning_signature: None,
        confidence: 0.8.try_into().unwrap(),
        status: ReflexStatus::Supported,
        evidence: vec![],
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    };
    r.b().cache.write().unwrap().reflexes = vec![reflex.clone()];
    // Synthetic in-memory rules must carry the same freshness metadata as loaded rules.
    let basis = hardknock::development::FreshnessBasis {
        origin_context: None,
        last_supported_at: chrono::Utc::now(),
        context: context.clone(),
        agent: hardknock::core::AgentIdentity {
            kind: "benchmark".into(),
            executable: "none".into(),
            version: None,
            model: None,
        },
        contradicted: false,
    };
    r.b()
        .cache
        .write()
        .unwrap()
        .reflex_freshness
        .insert(reflex.id.clone(), basis.clone());
    assert_eq!(
        r.b().handle(propose(&id, "supported", action(&f))).unwrap()["decision"],
        "warn"
    );
    let mut active = reflex;
    active.status = ReflexStatus::Active;
    r.b().cache.write().unwrap().reflexes = vec![active.clone()];
    assert_eq!(
        r.b().handle(propose(&id, "active", action(&f))).unwrap()["decision"],
        "replan"
    );
    active.trigger.context.os = Some("unmatched-os".into());
    r.b().cache.write().unwrap().reflexes = vec![active.clone(); 1000];
    assert_eq!(
        r.b()
            .handle(propose(&id, "different-scope", action(&f)))
            .unwrap()["decision"],
        "continue"
    );
    // All 1,000 lessons match the context/action; all reflexes need a scope check.
    // This deliberately exercises ranking and cloning, not only a fast empty-cache path.
    use hardknock::{
        core::{ExperienceId, HypothesisId, LessonId},
        lesson::{HeuristicConfidence, Lesson, LessonStatus},
        reflection::CandidateHypothesis,
    };
    let hypothesis = CandidateHypothesis {
        trigger: None,
        id: HypothesisId::new(),
        source_experience: ExperienceId::new(),
        created_at: chrono::Utc::now(),
        claim: "Benchmark-only evidence".into(),
        rationale: "Synthetic cache workload, never persisted as evidence".into(),
        context_match: ContextSelector::from_context(&context),
        avoid: ActionPattern::shell("printf hello"),
        prefer: ActionPattern::shell("printf safe"),
        generated_by: hardknock::core::AgentIdentity {
            kind: "benchmark".into(),
            executable: "none".into(),
            version: None,
            model: None,
        },
    };
    let mut lesson = Lesson::candidate(&hypothesis, &HeuristicConfidence);
    lesson.status = LessonStatus::CounterfactuallySupported;
    r.b().cache.write().unwrap().lessons = (0..1000)
        .map(|_| {
            let mut l = lesson.clone();
            l.id = LessonId::new();
            l
        })
        .collect();
    let mut timings = Vec::new();
    {
        let mut cache = r.b().cache.write().unwrap();
        cache.freshness = cache
            .lessons
            .iter()
            .map(|l| (l.id.clone(), basis.clone()))
            .collect();
    }
    for index in 0..200 {
        let started = Instant::now();
        let decision = r
            .b()
            .handle(propose(&id, &format!("bench-{index}"), action(&f)))
            .unwrap();
        timings.push(started.elapsed().as_micros());
        assert_eq!(decision["decision"], "advise");
    }
    timings.sort_unstable();
    let profile = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    // Shared CI runners can pause an unoptimized process long enough to make a
    // 25 ms wall-clock assertion noisy. Debug runs retain a generous regression
    // ceiling; the dedicated release-profile CI job enforces the latency target.
    let p95_limit_us = if cfg!(debug_assertions) {
        250_000
    } else {
        25_000
    };
    println!(
        "BRIDGE_1000_LESSONS_1000_REFLEXES_P95_US={} N=200 (full action handler; {profile} build; limit={p95_limit_us}us)",
        timings[189],
    );
    assert!(
        timings[189] < p95_limit_us,
        "actual P95={}us exceeded {profile} limit {p95_limit_us}us",
        timings[189]
    );
    let mut retrieved = r.b().cache.read().unwrap().retrieve(
        &context,
        "",
        vec![ActionPattern::shell("printf hello")],
    );
    retrieved[0].lesson.claim = "\"quoted 日本語\" ".repeat(500);
    let config = hardknock::bridge::config::BridgeConfig {
        max_context_bytes: 4096,
        ..Default::default()
    };
    let response = hardknock::bridge::cache::context_response(&id, &retrieved, &config);
    assert!(serde_json::to_vec(&response).unwrap().len() <= config.max_context_bytes);
}

#[tokio::test]
async fn client_deadline_bounds_a_stalled_local_peer() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    Store::open(&f.home).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    for (name, text) in [
        ("bridge-token", "private-test-token".into()),
        (
            "bridge-endpoint.json",
            json!({"transport":"tcp","address":listener.local_addr().unwrap().to_string()})
                .to_string(),
        ),
    ] {
        let path = f.home.join("run").join(name);
        fs::write(&path, text).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let stalled = tokio::spawn(async move {
        let (_stream, _) = listener.accept().await.unwrap();
        std::future::pending::<()>().await;
    });
    let mut client = BridgeClient::new(&f.home);
    client.timeout = Duration::from_millis(30);
    let started = Instant::now();
    let result = client.request(AgentEvent::Status).await;
    stalled.abort();
    let _ = stalled.await;
    assert!(result.unwrap_err().to_string().contains("timeout"));
    assert!(started.elapsed() < Duration::from_millis(500));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bridge_shutdown_cancels_and_reaps_a_running_evaluator() {
    let f = Fixture::new();
    config(&f, vec!["echo $$ > evaluator.pid; sleep 30".into()]);
    let cancel = Cancellation::default();
    let c = cancel.clone();
    let home = f.home.clone();
    let server = tokio::spawn(async move { transport::serve(&home, None, &c).await });
    for _ in 0..100 {
        if f.home.join("run/bridge-endpoint.json").exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    if server.is_finished() {
        panic!(
            "Bridge server exited before the shutdown test request: {:?}",
            server.await.unwrap()
        );
    }
    let mut client = BridgeClient::new(&f.home);
    client.timeout = Duration::from_secs(2);
    let session = client
        .request(AgentEvent::SessionStarted(SessionStarted {
            session_id: "shutdown-test".into(),
            agent: AgentIdentity::new("test-adapter"),
            cwd: f.repo.display().to_string(),
            repository: None,
            task: None,
            environment: Default::default(),
        }))
        .await
        .unwrap();
    let run = client
        .request(AgentEvent::RunCompleted(RunCompleted {
            hardknock_session_id: session["hardknock_session_id"].as_str().unwrap().into(),
            run_id: "run".into(),
            success: Some(true),
            final_message: None,
            duration_ms: 0,
            termination: RunTermination::Completed,
            external_metadata: Value::Null,
        }))
        .await
        .unwrap();
    for _ in 0..100 {
        if f.repo.join("evaluator.pid").exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let started = Instant::now();
    cancel.cancel();
    server.await.unwrap().unwrap();
    assert!(started.elapsed() < Duration::from_secs(3));
    let pid: i32 = fs::read_to_string(f.repo.join("evaluator.pid"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert_eq!(
        nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None),
        Err(nix::errno::Errno::ESRCH)
    );
    let store = Store::open(&f.home).unwrap();
    let experience_id = run["experience_id"].as_str().unwrap().parse().unwrap();
    let experience = store.experience(&experience_id).unwrap_or_else(|error| {
        panic!(
            "{error}; runs={:?}; events={:?}",
            store
                .bridge_runs(session["hardknock_session_id"].as_str().unwrap())
                .unwrap(),
            store.bridge_events(0).unwrap()
        )
    });
    assert_eq!(experience.outcome, Outcome::Interrupted);
    assert!(!f.home.join("run/bridge-token").exists());
}

#[tokio::test]
async fn runtime_refuses_foreign_paths_without_deleting_them() {
    let f = Fixture::new();
    Store::open(&f.home).unwrap();
    let path = f.home.join("run/hardknock.sock");
    fs::write(&path, "user data").unwrap();
    assert!(
        transport::serve(&f.home, None, &Cancellation::default())
            .await
            .is_err()
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), "user data");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn wire_rejects_bad_versions_unknown_fields_and_oversized_frames() {
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };
    let f = Fixture::new();
    let c = Cancellation::default();
    let cancel = c.clone();
    let home = f.home.clone();
    let server = tokio::spawn(async move { transport::serve(&home, Some(0), &cancel).await });
    for _ in 0..100 {
        if f.home.join("run/bridge-endpoint.json").exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let endpoint: Value =
        serde_json::from_slice(&fs::read(f.home.join("run/bridge-endpoint.json")).unwrap())
            .unwrap();
    let address = endpoint["address"].as_str().unwrap();
    let token = fs::read_to_string(f.home.join("run/bridge-token")).unwrap();
    for (version, payload, expected) in [
        ("unknown", json!({"event":"status"}), "unsupported_protocol"),
        (
            PROTOCOL_VERSION,
            json!({"event":"session_started","data":{"secret":"never returned"}}),
            "invalid_event",
        ),
    ] {
        let mut stream = TcpStream::connect(address).await.unwrap();
        let body = format!(
            "{}\n",
            json!({"protocol_version":version,"request_id":"r","token":token,"payload":payload})
        );
        stream.write_all(body.as_bytes()).await.unwrap();
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).await.unwrap();
        let response: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(response["error"]["code"], expected);
        assert!(!String::from_utf8_lossy(&bytes).contains("never returned"));
    }
    let mut stream = TcpStream::connect(address).await.unwrap();
    let _ = stream.write_all(&vec![b'x'; MAX_EVENT_BYTES + 1]).await;
    let mut bytes = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(2), stream.read_to_end(&mut bytes))
        .await
        .unwrap();
    assert!(bytes.is_empty());
    c.cancel();
    server.await.unwrap().unwrap();
}

#[test]
fn adapters_share_hierarchy_resolution_and_agent_reports_cannot_relax() {
    let f = Fixture::new();
    let store = Store::open(&f.home).unwrap();
    let h: hardknock::hierarchy::KnowledgeHierarchy = serde_json::from_slice(
        &fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("fixtures/hierarchy/idempotency/hierarchy.json"),
        )
        .unwrap(),
    )
    .unwrap();
    store.save_knowledge_hierarchy(&h).unwrap();
    let runtime = Runtime::new(&f.home);
    for agent in ["claude", "codex", "hermes", "shell"] {
        let id = start(runtime.b(), &f, agent, &format!("knowledge-{agent}"));
        let proposed = ActionProposed {
            hardknock_session_id: id,
            action_id: "retry".into(),
            action: NormalizedAction::Network {
                method: "POST".into(),
                target: "https://provider.invalid/mutation".into(),
            },
            context: ActionContext {
                can_intercept: true,
                knowledge_reports: std::collections::BTreeMap::from([(
                    "token_valid".into(),
                    hardknock::hierarchy::ScopeValue::Boolean(true),
                )]),
                ..Default::default()
            },
        };
        let response = runtime
            .b()
            .handle(AgentEvent::ActionProposed(proposed.clone()))
            .unwrap();
        assert!(
            response["knowledge"]["exceptions"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(
            !response["knowledge"]["constraints"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert!(
            runtime
                .b()
                .handle(AgentEvent::ActionProposed(proposed))
                .is_err()
        );
    }
}

#[test]
fn native_checked_correction_is_a_candidate_until_explicit_replay() {
    let f = Fixture::new();
    fs::write(f.repo.join("pnpm-workspace.yaml"), "packages: []\n").unwrap();
    support::git(&f.repo, &["add", "."]);
    support::git(&f.repo, &["commit", "-m", "workspace"]);
    config(&f, vec!["grep -qx fixed tracked.txt".into()]);
    let r = Runtime::new(&f.home);
    for (agent, command) in [("claude", "npm install"), ("codex", "pnpm install")] {
        let id = start(r.b(), &f, agent, agent);
        let action = NormalizedAction::Shell {
            command: command.into(),
            cwd: f.repo.canonicalize().unwrap().display().to_string(),
        };
        r.b()
            .handle(propose(&id, "install", action.clone()))
            .unwrap();
        if agent == "codex" {
            fs::write(f.repo.join("tracked.txt"), "fixed\n").unwrap();
        }
        r.b().handle(complete(&id, "install", action)).unwrap();
        finish(r.b(), &id);
        r.b().flush().unwrap();
    }
    let store = Store::open(&f.home).unwrap();
    let lessons = store.all_lessons().unwrap();
    assert_eq!(lessons.len(), 1);
    assert_eq!(
        lessons[0].status,
        hardknock::lesson::LessonStatus::Candidate
    );
    assert!(
        lessons[0]
            .prefer
            .as_ref()
            .unwrap()
            .matches_shell("pnpm install")
    );
    assert!(store.experiments().unwrap().is_empty());
    assert!(r.b().cache.read().unwrap().lessons.is_empty());
}

#[test]
fn checked_build_transfers_to_a_fresh_host_only_after_replay() {
    let f = Fixture::new();
    fs::write(
        f.repo.join("Makefile"),
        "default:\n\t@echo draft > tracked.txt\nbuild:\n\t@echo ready > tracked.txt\n",
    )
    .unwrap();
    support::git(&f.repo, &["add", "Makefile"]);
    support::git(&f.repo, &["commit", "-m", "make targets"]);
    config(&f, vec!["grep -qx ready tracked.txt".into()]);
    let r = Runtime::new(&f.home);
    for (name, cmd) in [("initial", "make"), ("corrected", "make build")] {
        let session = start(r.b(), &f, "claude", name);
        let action = NormalizedAction::Shell {
            command: cmd.into(),
            cwd: f.repo.canonicalize().unwrap().display().to_string(),
        };
        r.b()
            .handle(propose(&session, name, action.clone()))
            .unwrap();
        let status = std::process::Command::new("/bin/sh")
            .args(["-c", cmd])
            .current_dir(&f.repo)
            .status()
            .unwrap();
        assert!(status.success());
        r.b().handle(complete(&session, name, action)).unwrap();
        finish(r.b(), &session);
        r.b().flush().unwrap();
        fs::write(f.repo.join("tracked.txt"), "original\n").unwrap();
    }
    let candidate = f.cli(&["lessons", "list"], 0);
    let id = candidate["lessons"][0]["id"].as_str().unwrap();
    let query = |name: &str, task: &str| {
        let session = start(r.b(), &f, "codex", name);
        r.b()
            .handle(AgentEvent::ContextRequested(ContextRequested {
                action: None,
                hardknock_session_id: session,
                task: Some(task.into()),
            }))
            .unwrap()["relevant_experience"]
            .clone()
    };
    assert_eq!(query("before", "Evaluate tracked state"), json!([]));
    let tested = f.cli(&["experiment", "run", "--lesson", id], 0);
    assert_eq!(
        tested["experiment"]["plan"]["external_reconstruction"],
        true
    );
    assert_eq!(query("after", "Evaluate tracked state")[0]["id"], id);
    assert_eq!(query("different", "Read other.py"), json!([]));
    f.assert_source_unchanged();
}

fn checkpoint(b: &Bridge, id: &str, run: &str, termination: RunTermination) -> Value {
    let event = AgentEvent::RunCompleted(RunCompleted {
        hardknock_session_id: id.into(),
        run_id: run.into(),
        success: Some(true),
        final_message: None,
        duration_ms: 10,
        termination,
        external_metadata: Value::Null,
    });
    let first = b.handle(event.clone()).unwrap();
    b.flush().unwrap();
    let duplicate = b.handle(event).unwrap();
    assert_eq!(first["experience_id"], duplicate["experience_id"]);
    Store::open(&b.home)
        .unwrap()
        .episode_report(None, false)
        .unwrap()["episodes"][0]
        .clone()
}

fn observe_step(b: &Bridge, f: &Fixture, id: &str, key: &str, action: NormalizedAction) {
    b.handle(propose(id, key, action.clone())).unwrap();
    if let NormalizedAction::Shell { command, .. } = &action {
        let status = std::process::Command::new("/bin/sh")
            .args(["-c", command])
            .current_dir(&f.repo)
            .status()
            .unwrap();
        assert!(status.success());
    }
    b.handle(complete(id, key, action.clone())).unwrap();
    assert_eq!(
        b.handle(complete(id, key, action)).unwrap()["duplicate"],
        true
    );
}
fn observed_shell(b: &Bridge, f: &Fixture, id: &str, key: &str, cmd: &str) {
    observe_step(
        b,
        f,
        id,
        key,
        NormalizedAction::Shell {
            command: cmd.into(),
            cwd: f.repo.display().to_string(),
        },
    );
}

#[test]
fn checked_episode_survives_restart_and_replays_across_different_layouts() {
    for (output, src) in [
        ("sdk/v1/payments.py", "specs/api.in"),
        ("web/types.ts", "contracts/render.txt"),
        ("config.json", "inputs/settings.toml"),
    ] {
        let f = Fixture::new();
        for name in [output, src] {
            let path = f.repo.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "old\n").unwrap();
        }
        support::git(&f.repo, &["add", "."]);
        support::git(&f.repo, &["commit", "-m", "project"]);
        config(
            &f,
            vec![format!("grep -qx new {src} && cmp {src} {output}")],
        );
        let r = Runtime::new(&f.home);
        let id = start(r.b(), &f, "writer", "work");
        observe_step(
            r.b(),
            &f,
            &id,
            "read",
            NormalizedAction::FileRead {
                path: output.into(),
            },
        );
        observed_shell(r.b(), &f, &id, "direct", &format!("echo new > {output}"));
        let failure = checkpoint(r.b(), &id, "failed", RunTermination::Completed);
        assert_eq!(failure["reason"], "awaiting_correction", "{failure}");
        drop(r);
        let r = Runtime::new(&f.home);
        observed_shell(r.b(), &f, &id, "again", &format!("echo new > {output}"));
        checkpoint(r.b(), &id, "repeat", RunTermination::Completed);
        observe_step(
            r.b(),
            &f,
            &id,
            "inspect",
            NormalizedAction::FileRead { path: src.into() },
        );
        observed_shell(r.b(), &f, &id, "edit", &format!("echo new > {src}"));
        observed_shell(r.b(), &f, &id, "generate", &format!("cp {src} {output}"));
        let episode = checkpoint(r.b(), &id, "correct", RunTermination::Completed);
        assert_eq!(episode["classification"], "candidate", "{episode}");
        assert_eq!(episode["attempts"].as_array().unwrap().len(), 3);
        assert_eq!(
            episode["attempts"][2]["actions"][2]["category"],
            "regenerate"
        );
        assert!(!episode.to_string().contains(output));
        assert_eq!(
            f.cli(&["episodes", "candidates"], 0)["result"]["episodes"],
            json!([episode])
        );
        let lesson = episode["lesson"].as_str().unwrap();
        assert_eq!(
            f.cli(&["lessons", "list"], 0)["lessons"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        for name in [output, src] {
            fs::write(f.repo.join(name), "old\n").unwrap();
        }
        let result = f.cli(&["experiment", "run", "--lesson", lesson], 0);
        assert_eq!(
            result["experiment"]["conclusion"], "supports_hypothesis",
            "{result}"
        );
        let explain = f.cli(&["episodes", "explain", episode["id"].as_str().unwrap()], 0);
        assert_eq!(explain["result"]["classification"], "replay_supported");
        let consumer = start(r.b(), &f, "consumer", "fresh");
        let context = |path: &str| {
            r.b()
                .handle(AgentEvent::ContextRequested(ContextRequested {
                    hardknock_session_id: consumer.clone(),
                    task: Some(format!("Rewrite {output}")),
                    action: Some(hardknock::applicability::ActionHint::Edit {
                        target: path.into(),
                        component: None,
                    }),
                }))
                .unwrap()
        };
        assert_eq!(context(output)["relevant_experience"][0]["id"], lesson);
        assert_eq!(context(src)["relevant_experience"], json!([]));
        assert_eq!(
            f.cli(&["episodes", "list"], 0)["result"]["episodes"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        f.assert_source_unchanged();
    }
}

#[test]
fn episodes_abstain_on_interruptions_untrusted_claims_and_overlapping_actions() {
    let f = Fixture::new();
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "host", "claim");
    assert_eq!(
        checkpoint(r.b(), &id, "none", RunTermination::Completed)["reason"],
        "missing_check"
    );
    drop(r);
    config(&f, vec!["true".into()]);
    let r = Runtime::new(&f.home);
    for (name, a, expected) in [
        (
            "outside",
            NormalizedAction::Network {
                method: "POST".into(),
                target: "remote".into(),
            },
            "external_effect",
        ),
        (
            "secret",
            NormalizedAction::FileRead {
                path: "[REDACTED]".into(),
            },
            "redacted",
        ),
        (
            "opaque",
            NormalizedAction::ToolCall {
                tool: "custom".into(),
                arguments: Value::Null,
            },
            "unknown_operation",
        ),
    ] {
        let id = start(r.b(), &f, "host", name);
        observe_step(r.b(), &f, &id, "action", a);
        let result = checkpoint(r.b(), &id, name, RunTermination::Completed);
        assert_eq!(result["reason"], expected, "{result}");
    }
    let id = start(r.b(), &f, "host", "overlap");
    let a = NormalizedAction::FileRead {
        path: "tracked.txt".into(),
    };
    r.b().handle(propose(&id, "outer", a.clone())).unwrap();
    observe_step(r.b(), &f, &id, "inner", a.clone());
    r.b().handle(complete(&id, "outer", a)).unwrap();
    assert_eq!(
        checkpoint(r.b(), &id, "parallel", RunTermination::Completed)["reason"],
        "concurrent_activity"
    );
    assert_eq!(
        checkpoint(r.b(), &id, "cancel", RunTermination::Interrupted)["reason"],
        "interrupted"
    );
    assert!(
        Store::open(&f.home)
            .unwrap()
            .all_lessons()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn episode_boundaries_separate_new_tasks_transient_failures_and_changed_checks() {
    let f = Fixture::new();
    fs::write(
        f.repo.join("Makefile"),
        "default:\n\t@true\nbuild:\n\t@true\n",
    )
    .unwrap();
    support::git(&f.repo, &["add", "Makefile"]);
    support::git(&f.repo, &["commit", "-m", "build"]);
    let repo = f.repo.canonicalize().unwrap();
    let path = repo.join("ignored.txt");
    let check = "test -e ignored.txt";
    config(&f, vec![check.into()]);
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "host", "boundaries");
    let first = |key: &str| {
        observed_shell(r.b(), &f, &id, key, "make");
        checkpoint(r.b(), &id, key, RunTermination::Completed)
    };
    let refresh = |task: &str| {
        r.b()
            .handle(AgentEvent::ContextRequested(ContextRequested {
                action: None,
                hardknock_session_id: id.clone(),
                task: Some(task.into()),
            }))
            .unwrap();
    };
    first("a");
    refresh("new objective");
    fs::write(&path, "ready").unwrap();
    observed_shell(r.b(), &f, &id, "b", "make build");
    assert_eq!(
        checkpoint(r.b(), &id, "b", RunTermination::Completed)["reason"],
        "ambiguous_task"
    );
    fs::remove_file(&path).unwrap();
    refresh("second");
    first("c");
    fs::write(&path, "ready").unwrap();
    observed_shell(r.b(), &f, &id, "d", "make");
    assert_eq!(
        checkpoint(r.b(), &id, "d", RunTermination::Completed)["reason"],
        "transient_failure"
    );
    fs::remove_file(&path).unwrap();
    refresh("third");
    first("e");
    drop(r);
    config(&f, vec!["true".into()]);
    let r = Runtime::new(&f.home);
    observed_shell(r.b(), &f, &id, "f", "make build");
    assert_eq!(
        checkpoint(r.b(), &id, "f", RunTermination::Completed)["reason"],
        "changed_criteria"
    );
    fs::write(f.repo.join("tracked.txt"), "unobserved").unwrap();
    observed_shell(r.b(), &f, &id, "g", "make build");
    assert_eq!(
        checkpoint(r.b(), &id, "g", RunTermination::Completed)["reason"],
        "unrelated_changes"
    );
    assert!(
        Store::open(&f.home)
            .unwrap()
            .all_lessons()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn independent_episodes_do_not_share_failures_and_replay_can_contradict() {
    let f = Fixture::new();
    for path in ["model.in", "result.txt"] {
        fs::write(f.repo.join(path), "old\n").unwrap();
    }
    support::git(&f.repo, &["add", "."]);
    support::git(&f.repo, &["commit", "-m", "tracked inputs"]);
    // A check dependent on ignored state reverses its verdict on the clean reconstruction.
    fs::write(f.repo.join("ignored.txt"), "local").unwrap();
    config(
        &f,
        vec![
            "if test -f ignored.txt; then grep -qx new model.in; else grep -qx old model.in; fi"
                .into(),
        ],
    );
    let r = Runtime::new(&f.home);
    let session = start(r.b(), &f, "writer", "multiple");
    let mut ids = Vec::new();
    for key in ["one", "two"] {
        r.b()
            .handle(AgentEvent::ContextRequested(ContextRequested {
                hardknock_session_id: session.clone(),
                task: Some(key.into()),
                action: None,
            }))
            .unwrap();
        observed_shell(
            r.b(),
            &f,
            &session,
            &format!("fail-{key}"),
            "echo new > result.txt",
        );
        let failure = checkpoint(
            r.b(),
            &session,
            &format!("failure-{key}"),
            RunTermination::Completed,
        );
        observed_shell(
            r.b(),
            &f,
            &session,
            &format!("edit-{key}"),
            "echo new > model.in",
        );
        observed_shell(
            r.b(),
            &f,
            &session,
            &format!("copy-{key}"),
            "cp model.in result.txt",
        );
        let candidate = checkpoint(
            r.b(),
            &session,
            &format!("success-{key}"),
            RunTermination::Completed,
        );
        assert_eq!(candidate["classification"], "candidate", "{candidate}");
        assert_eq!(candidate["attempts"].as_array().unwrap().len(), 2);
        assert_eq!(candidate["attempts"][0], failure["attempts"][0]);
        ids.push(candidate);
        for name in ["model.in", "result.txt"] {
            fs::write(f.repo.join(name), "old\n").unwrap();
        }
    }
    assert_ne!(ids[0]["id"], ids[1]["id"]);
    assert_ne!(ids[0]["lesson"], ids[1]["lesson"]);
    let replay = f.cli(
        &[
            "experiment",
            "run",
            "--lesson",
            ids[0]["lesson"].as_str().unwrap(),
        ],
        0,
    );
    assert_eq!(
        replay["experiment"]["conclusion"], "contradicts_hypothesis",
        "{replay}"
    );
    let inspect = |i: usize| {
        f.cli(&["episodes", "explain", ids[i]["id"].as_str().unwrap()], 0)["result"].clone()
    };
    assert_eq!(inspect(0)["classification"], "contradicted");
    assert_eq!(inspect(1), ids[1]);
    assert_eq!(
        f.cli(&["lessons", "search", "--target", "result.txt"], 0)["report"]["matches"],
        json!([])
    );
    let db = rusqlite::Connection::open(f.home.join("hardknock.db")).unwrap();
    assert!(
        db.execute("UPDATE learning_episodes SET data='{}'", [])
            .is_err()
    );
    assert!(db.execute("DELETE FROM learning_episodes", []).is_err());
}

#[test]
fn episode_rejects_parallel_sessions_and_environment_changes() {
    let f = Fixture::new();
    config(&f, vec!["true".into()]);
    let r = Runtime::new(&f.home);
    let a = start(r.b(), &f, "parent", "a");
    let b = start(r.b(), &f, "child", "b");
    let pending = NormalizedAction::FileWrite {
        path: "tracked.txt".into(),
    };
    r.b().handle(propose(&a, "pending", pending)).unwrap();
    let read = NormalizedAction::FileRead {
        path: "tracked.txt".into(),
    };
    observe_step(r.b(), &f, &b, "read", read.clone());
    assert_eq!(
        checkpoint(r.b(), &b, "overlap", RunTermination::Completed)["reason"],
        "concurrent_activity"
    );
    let mut proposal = propose(&a, "changed", read.clone());
    if let AgentEvent::ActionProposed(p) = &mut proposal {
        p.context.config_changed = true;
    }
    r.b()
        .handle(complete(
            &a,
            "pending",
            NormalizedAction::FileWrite {
                path: "tracked.txt".into(),
            },
        ))
        .unwrap();
    r.b().handle(proposal).unwrap();
    r.b().handle(complete(&a, "changed", read)).unwrap();
    assert_eq!(
        checkpoint(r.b(), &a, "changed", RunTermination::Completed)["reason"],
        "changed_environment"
    );
}

#[test]
fn episode_without_executable_patch_stays_private_and_cannot_replay() {
    let f = Fixture::new();
    fs::write(f.repo.join("source"), "old\n").unwrap();
    support::git(&f.repo, &["add", "source"]);
    support::git(&f.repo, &["commit", "-m", "source"]);
    config(&f, vec!["cmp source tracked.txt".into()]);
    let r = Runtime::new(&f.home);
    let session = start(r.b(), &f, "editor", "file-events");
    for path in ["tracked.txt", "source"] {
        let event = NormalizedAction::FileWrite { path: path.into() };
        r.b()
            .handle(propose(&session, path, event.clone()))
            .unwrap();
        fs::write(f.repo.join(path), "new\n").unwrap();
        r.b().handle(complete(&session, path, event)).unwrap();
        if path == "tracked.txt" {
            checkpoint(r.b(), &session, "direct", RunTermination::Completed);
        }
    }
    observed_shell(r.b(), &f, &session, "regen", "cp source tracked.txt");
    let result = checkpoint(r.b(), &session, "corrected", RunTermination::Completed);
    assert_eq!(result["classification"], "candidate", "{result}");
    assert_eq!(result["reason"], "no_replay_recipe");
    assert_eq!(result["replay_available"], false);
    assert!(result["lesson"].is_null());
    assert!(
        Store::open(&f.home)
            .unwrap()
            .all_lessons()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn episode_insert_failure_rolls_back_the_whole_recording() {
    let f = Fixture::new();
    config(&f, vec!["true".into()]);
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "host", "interrupted-write");
    let db = rusqlite::Connection::open(f.home.join("hardknock.db")).unwrap();
    db.execute_batch("CREATE TRIGGER interrupt_recording BEFORE INSERT ON learning_episodes BEGIN SELECT RAISE(ABORT,'injected failure'); END;").unwrap();
    let ticket = finish(r.b(), &id);
    let _ = r.b().flush();
    drop(r);
    let reopened = Store::open(&f.home).unwrap();
    assert_eq!(reopened.bridge_runs(&id).unwrap()[0].status, "failed");
    let count: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM experiences WHERE id=?1",
            [ticket["experience_id"].as_str().unwrap()],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 0);
    assert_eq!(
        reopened.episode_report(None, false).unwrap()["episodes"],
        json!([])
    );
}

#[test]
fn episode_evaluator_mutation_is_not_attributed_to_the_adapter() {
    let f = Fixture::new();
    config(&f, vec!["echo other > tracked.txt".into()]);
    let r = Runtime::new(&f.home);
    let id = start(r.b(), &f, "host", "side-effect");
    observed_shell(r.b(), &f, &id, "edit", "echo new > tracked.txt");
    assert_eq!(
        checkpoint(r.b(), &id, "check", RunTermination::Completed)["reason"],
        "evaluator_mutation"
    );
}

#[test]
fn quiet_verification_is_explicit_revocable_and_invalidated_by_marker_changes() {
    let f = Fixture::new();
    fs::write(f.repo.join("Makefile"), "test:\n\t@true\n").unwrap();
    support::git(&f.repo, &["add", "."]);
    support::git(&f.repo, &["commit", "-m", "verification"]);
    let check = "echo ran > ignored.txt && test -f tracked.txt";
    let preview = f.cli(&["learning", "verify", "--check", check], 0);
    let runtime = Runtime::new(&f.home);
    let run = |key: &str| {
        let session = start(runtime.b(), &f, "native", key);
        let ticket = finish(runtime.b(), &session);
        runtime.b().flush().unwrap();
        Store::open(&f.home)
            .unwrap()
            .experience(&ticket["experience_id"].as_str().unwrap().parse().unwrap())
            .unwrap()
            .outcome
    };
    assert_eq!(run("no-consent"), Outcome::Inconclusive);
    let approve = || {
        f.cli(
            &[
                "learning",
                "verify",
                "--check",
                check,
                "--approve",
                preview["result"]["approval_digest"].as_str().unwrap(),
            ],
            0,
        )
    };
    approve();
    f.cli(&["learning", "mode", "off"], 0);
    assert_eq!(run("disabled"), Outcome::Inconclusive);
    assert!(!f.repo.join("ignored.txt").exists());
    assert_eq!(f.cli(&["status"], 0)["counts"]["learning"]["episodes"], 1);
    f.cli(&["learning", "mode", "observe"], 0);
    assert_eq!(run("checked"), Outcome::Success);
    assert_eq!(
        fs::read_to_string(f.repo.join("ignored.txt")).unwrap(),
        "ran\n"
    );
    fs::remove_file(f.repo.join("ignored.txt")).unwrap();
    f.cli(&["learning", "revoke"], 0);
    assert_eq!(run("revoked"), Outcome::Inconclusive);
    approve();
    fs::write(f.repo.join("Makefile"), "test:\n\t@false\n").unwrap();
    assert_eq!(run("changed"), Outcome::Inconclusive);
    assert!(!f.repo.join("ignored.txt").exists());
    assert!(
        Store::open(&f.home)
            .unwrap()
            .all_lessons()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn checked_copy_and_scoped_context_agree_across_cli_and_bridge() {
    use hardknock::applicability::ActionHint;
    let f = Fixture::new();
    let output = "north/dist/client.ts";
    let other = "south/dist/client.ts";
    let source = "north/models/wire.def";
    for path in [output, other, source] {
        fs::create_dir_all(f.repo.join(path).parent().unwrap()).unwrap();
        fs::write(f.repo.join(path), "old\n").unwrap();
    }
    support::git(&f.repo, &["add", "."]);
    support::git(&f.repo, &["commit", "-m", "artifacts"]);
    let train = |path: &str, status| {
        f.cli(
            &[
                "run",
                "--script",
                &format!("echo revised > {path}"),
                "--check",
                &format!("cp {source} {output} && grep -qx revised {output}"),
                "--with-experience",
                "Publish client definitions",
            ],
            status,
        )
    };
    train(output, 1);
    let result = train(source, 0);
    let lesson = result["lesson"]["id"].as_str().unwrap();
    assert_eq!(result["lesson"]["status"], "candidate");
    assert_eq!(
        f.cli(&["lessons", "search", "--target", output], 0)["report"]["matches"],
        json!([])
    );
    f.cli(&["experiment", "run", "--lesson", lesson], 0);
    let r = Runtime::new(&f.home);
    let session = start(r.b(), &f, "reader", "read");
    let task = format!("Compare {output} and {other}");
    let query = |action| {
        r.b()
            .handle(AgentEvent::ContextRequested(ContextRequested {
                hardknock_session_id: session.clone(),
                task: Some(task.clone()),
                action,
            }))
            .unwrap()
    };
    let search = |opts: &[&str]| {
        f.cli(
            &[&["lessons", "search", "--task", &task][..], opts].concat(),
            0,
        )["report"]
            .clone()
    };
    assert_eq!(search(&[])["excluded"][0]["code"], "ambiguous_target");
    assert_eq!(query(None)["needs_context"], "ambiguous_target");
    let resolve = |component: Option<&str>| {
        Some(ActionHint::ResolveEdit {
            component: component.map(String::from),
            active_files: vec![],
        })
    };
    assert_eq!(
        query(resolve(Some("north")))["relevant_experience"][0]["id"],
        lesson
    );
    assert_eq!(
        search(&["--component", "north"])["matches"][0]["lesson"]["id"],
        lesson
    );
    assert_eq!(
        search(&["--active-file", output])["matches"][0]["lesson"]["id"],
        lesson
    );
    assert_eq!(search(&["--active-file", other])["matches"], json!([]));
    assert_eq!(query(resolve(None))["needs_context"], "ambiguous_target");
    observe_step(
        r.b(),
        &f,
        &session,
        "inspect",
        NormalizedAction::FileRead {
            path: output.into(),
        },
    );
    assert_eq!(query(resolve(None))["relevant_experience"][0]["id"], lesson);
    let edit = |p: &str| {
        Some(ActionHint::Edit {
            target: p.into(),
            component: None,
        })
    };
    assert_eq!(query(edit(other))["relevant_experience"], json!([]));
    assert_eq!(query(edit(output))["relevant_experience"][0]["id"], lesson);
    fs::write(f.repo.join(source), "dirty\n").unwrap();
    // Read-only CLI search already refuses dirty checkouts at capture.
    assert_eq!(
        f.command()
            .args(["lessons", "search", "--target", output])
            .output()
            .unwrap()
            .status
            .code(),
        Some(5)
    );
    assert_eq!(query(edit(output))["relevant_experience"], json!([]));
    fs::write(f.repo.join(source), "old\n").unwrap();
    assert_eq!(query(edit(output))["relevant_experience"][0]["id"], lesson);
    let propose_edit = |key: &str| {
        r.b()
            .handle(AgentEvent::ActionProposed(ActionProposed {
                hardknock_session_id: session.clone(),
                action_id: key.into(),
                action: NormalizedAction::FileWrite {
                    path: output.into(),
                },
                context: ActionContext {
                    can_intercept: true,
                    ..Default::default()
                },
            }))
            .unwrap()
    };
    let advice = propose_edit("pre-edit");
    assert!(advice.to_string().contains(source), "{advice}");
    r.b()
        .handle(AgentEvent::LessonRejected(LessonFeedback {
            hardknock_session_id: session.clone(),
            lesson_id: lesson.into(),
            reason: RejectionReason::ContextMismatch,
            detail: None,
        }))
        .unwrap();
    assert!(!propose_edit("declined-edit").to_string().contains(source));
    assert_eq!(query(edit(output))["relevant_experience"], json!([]));
    assert_eq!(
        search(&["--target", output])["matches"][0]["lesson"]["id"],
        lesson
    );
    fs::write(f.repo.join(source), "revised input\n").unwrap();
    support::git(&f.repo, &["commit", "-am", "new source"]);
    assert_eq!(
        search(&["--target", output])["excluded"][0]["code"],
        "stale_evidence"
    );
}
