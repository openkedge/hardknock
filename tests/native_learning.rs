// SPDX-License-Identifier: Apache-2.0
mod support;
use hardknock::{bridge::transport, cancellation::Cancellation, integrations::claude};
use serde_json::{Value, json};
use std::{
    fs,
    time::{Duration, Instant},
};
use support::{Fixture, git};

const SOURCE: &str = "rules/inputs.txt";
const OUTPUT: &str = "lib/client.rs";
const CHECK: &str = "make test";

fn project() -> Fixture {
    let f = Fixture::new();
    for file in [SOURCE, OUTPUT] {
        fs::create_dir_all(f.repo.join(file).parent().unwrap()).unwrap();
        fs::write(f.repo.join(file), "original\n").unwrap();
    }
    fs::write(f.repo.join("payload.txt"), "revision\n").unwrap();
    fs::write(
        f.repo.join("Makefile"),
        format!("test:\n\t@cmp payload.txt {SOURCE} && cmp {SOURCE} {OUTPUT}\n"),
    )
    .unwrap();
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "native project"]);
    f
}

fn approve(f: &Fixture) {
    let review = f.cli(&["learning", "verify", "--check", CHECK], 0);
    let token = review["result"]["approval_digest"].as_str().unwrap();
    assert_eq!(review["result"]["plan"]["native_checkpoint"], CHECK);
    f.cli(
        &["learning", "verify", "--check", CHECK, "--approve", token],
        0,
    );
}

async fn serve(f: &Fixture) -> (Cancellation, tokio::task::JoinHandle<()>) {
    let cancel = Cancellation::default();
    let signal = cancel.clone();
    let home = f.home.clone();
    let task = tokio::spawn(async move { transport::serve(&home, None, &signal).await.unwrap() });
    for _ in 0..200 {
        if f.home.join("run/bridge-endpoint.json").exists() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    (cancel, task)
}
async fn event(f: &Fixture, session: &str, kind: &str, mut body: Value) -> Value {
    body["session_id"] = json!(session);
    body["hook_event_name"] = json!(kind);
    body["cwd"] = json!(f.repo);
    claude::handle(&f.home, body).await.unwrap()
}
async fn start(f: &Fixture, id: &str) {
    event(f, id, "SessionStart", json!({"source":"startup"})).await;
    event(
        f,
        id,
        "UserPromptSubmit",
        json!({"prompt":"private fixture task abc"}),
    )
    .await;
}

async fn tool(f: &Fixture, key: &str, name: &str, input: Value, success: bool) {
    let mut body = json!({"tool_name":name,"tool_input":input,"tool_use_id":key});
    event(f, "writer", "PreToolUse", body.clone()).await;
    match name {
        "Read" => {
            fs::read(f.repo.join(input["file_path"].as_str().unwrap())).unwrap();
        }
        "Edit" | "Write" => {
            let dest = f.repo.join(input["file_path"].as_str().unwrap());
            if name == "Edit" {
                assert_eq!(fs::read_to_string(&dest).unwrap(), input["old_string"]);
            }
            fs::write(dest, "revision\n").unwrap();
        }
        "Bash" => {
            let output = std::process::Command::new("/bin/sh")
                .args(["-c", input["command"].as_str().unwrap()])
                .current_dir(&f.repo)
                .output()
                .unwrap();
            assert_eq!(output.status.success(), success);
        }
        _ => unreachable!(),
    }
    let post = if success {
        "PostToolUse"
    } else {
        "PostToolUseFailure"
    };
    if !success {
        body["error"] = json!("test failure");
    }
    event(f, "writer", post, body.clone()).await;
    event(f, "writer", post, body).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_hooks_checkpoint_two_failures_restart_and_deliver_one_correction() {
    let f = project();
    approve(&f);
    let (cancel, server) = serve(&f).await;
    let begin = Instant::now();
    start(&f, "writer").await;
    tool(&f, "1", "Read", json!({"file_path":"payload.txt"}), true).await;
    tool(
        &f,
        "2",
        "Edit",
        json!({"file_path":OUTPUT,"old_string":"original\n","new_string":"revision\n"}),
        true,
    )
    .await;
    tool(&f, "3", "Bash", json!({"command":CHECK}), false).await;
    let first = begin.elapsed();
    let report = || f.cli(&["episodes", "list"], 0)["result"]["episodes"].clone();
    assert_eq!(report()[0]["reason"], "awaiting_correction", "{}", report());
    cancel.cancel();
    server.await.unwrap();
    let (cancel, server) = serve(&f).await;
    tool(&f, "4", "Read", json!({"file_path":"payload.txt"}), true).await;
    tool(
        &f,
        "5",
        "Write",
        json!({"file_path":OUTPUT,"content":"revision\n"}),
        true,
    )
    .await;
    tool(&f, "6", "Bash", json!({"command":CHECK}), false).await;
    tool(&f, "7", "Read", json!({"file_path":"payload.txt"}), true).await;
    tool(
        &f,
        "8",
        "Edit",
        json!({"file_path":SOURCE,"old_string":"original\n","new_string":"revision\n"}),
        true,
    )
    .await;
    tool(
        &f,
        "9",
        "Bash",
        json!({"command":format!("cp {SOURCE} {OUTPUT}")}),
        true,
    )
    .await;
    tool(&f, "10", "Bash", json!({"command":CHECK}), true).await;
    let episodes = report();
    assert_eq!(episodes.as_array().unwrap().len(), 3, "{episodes}");
    assert_eq!(episodes[0]["classification"], "candidate", "{episodes}");
    assert_eq!(episodes[0]["attempts"].as_array().unwrap().len(), 3);
    let lesson = episodes[0]["lesson"].as_str().unwrap();
    let stop = json!({"stop_id":"only-turn"});
    event(&f, "writer", "Stop", stop.clone()).await;
    event(&f, "writer", "Stop", stop).await;
    assert_eq!(report(), episodes);
    event(&f, "writer", "SessionEnd", json!({})).await;
    let inbox = f.cli(&["learning", "inbox"], 0);
    assert_eq!(inbox["result"]["items"].as_array().unwrap().len(), 1);
    for path in [SOURCE, OUTPUT] {
        fs::write(f.repo.join(path), "original\n").unwrap();
    }
    let plan = f.cli(&["experiment", "plan", "--lesson", lesson], 0);
    let token = plan["result"]["approval_digest"].as_str().unwrap();
    f.cli(
        &["experiment", "run", "--lesson", lesson, "--approve", token],
        0,
    );
    assert_eq!(report()[0]["classification"], "replay_supported");
    println!(
        "first_checkpoint_ms={} replay_supported_ms={} actions=10 reviews=1 duplicates=0",
        first.as_millis(),
        begin.elapsed().as_millis()
    );
    start(&f, "consumer").await;
    for (key, path, expected) in [
        ("x", OUTPUT, true),
        ("y", OUTPUT, false),
        ("z", "other.rs", false),
    ] {
        let body = json!({"tool_name":"Edit","tool_input":{"file_path":path},"tool_use_id":key});
        let advice = event(&f, "consumer", "PreToolUse", body).await;
        assert_eq!(advice.to_string().contains(SOURCE), expected, "{advice}");
        assert!(advice["hookSpecificOutput"]["permissionDecision"].is_null());
    }
    event(&f, "other", "SessionStart", json!({"source":"startup"})).await;
    let reply = event(
        &f,
        "other",
        "UserPromptSubmit",
        json!({"prompt":"check spelling in README"}),
    )
    .await;
    assert!(!reply.to_string().contains(SOURCE));
    let status = f.cli(&["status"], 0);
    assert!(!status.to_string().contains("private fixture"));
    assert_eq!(status["counts"]["learning"]["verified"], 1);
    assert_eq!(
        status["counts"]["learning"]["observed_failures"], 2,
        "{status}"
    );
    assert_eq!(status["counts"]["learning"]["advice_deliveries"], 1);
    cancel.cancel();
    server.await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn native_observation_gaps_are_sticky_and_explainable() {
    let f = project();
    approve(&f);
    let (cancel, server) = serve(&f).await;
    for reason in [
        "ambiguous_writer",
        "concurrent_activity",
        "interrupted",
        "missing_observation",
        "unrelated_changes",
        "changed_repository",
    ] {
        start(&f, reason).await;
        let mut read = json!({"tool_name":"Read","tool_input":{"file_path":"payload.txt"},"tool_use_id":"first"});
        if reason == "ambiguous_writer" {
            read["agent_id"] = json!("nested");
        }
        if reason == "missing_observation" {
            read["session_id"] = json!(reason);
            read["cwd"] = json!(f.repo);
            read["hook_event_name"] = json!("PostToolUse");
            assert!(claude::handle(&f.home, read).await.is_err());
        } else {
            event(&f, reason, "PreToolUse", read.clone()).await;
            match reason {
                "concurrent_activity" => {
                    let mut second = read.clone();
                    second["tool_use_id"] = json!("second");
                    event(&f, reason, "PreToolUse", second).await;
                }
                "interrupted" => read["is_interrupt"] = json!(true),
                "unrelated_changes" => fs::write(f.repo.join(SOURCE), "external\n").unwrap(),
                "changed_repository" => {
                    git(&f.repo, &["commit", "--allow-empty", "-m", "changed"]);
                }
                _ => (),
            }
            event(
                &f,
                reason,
                if reason == "interrupted" {
                    "PostToolUseFailure"
                } else {
                    "PostToolUse"
                },
                read,
            )
            .await;
        }
        let check =
            json!({"tool_name":"Bash","tool_input":{"command":CHECK},"tool_use_id":"check"});
        event(&f, reason, "PreToolUse", check.clone()).await;
        event(&f, reason, "PostToolUseFailure", check).await;
        let status = f.cli(&["status"], 0);
        assert_eq!(
            status["counts"]["diagnostics"]["reason"], reason,
            "{status}"
        );
        assert_eq!(status["counts"]["learning"]["candidate_corrections"], 0);
        event(&f, reason, "SessionEnd", json!({})).await;
        if reason == "unrelated_changes" {
            fs::write(f.repo.join(SOURCE), "original\n").unwrap();
        }
    }
    cancel.cancel();
    server.await.unwrap();
}

#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn codex_build_recovery_before_turn_end() {
    use hardknock::integrations::codex;
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    fs::write(f.repo.join(".gitignore"), "/result\n/verified\n").unwrap();
    // The mock host may overwrite the ignored build product as soon as
    // it sees the marker. Read and save the first verdict before signaling.
    fs::write(
        f.repo.join("Makefile"),
        concat!(
            "default:\n\t@echo draft > result\n",
            "build:\n\t@echo ready > result\n",
            "test:\n\t@status=0; grep -qx ready result || status=$$?; ",
            "touch verified; exit $$status\n",
        ),
    )
    .unwrap();
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "build targets"]);
    approve(&f);
    // A private copy of the protocol fixture simulates the two ignored
    // build products. No shell input is executed by the mock App Server.
    let executable = f.temp.path().join("app.py");
    let fixture = include_str!("../integrations/codex/fixtures/fake_app_server.py");
    let driver = fixture
        .split_once("        events = ")
        .unwrap()
        .0
        .to_owned()
        + r#"        for i, (command, code) in enumerate([("make",0),("make test",1),("make build",0),("make test",0)]):
            item = dict(type="commandExecution", id=str(i), command=command, cwd=cwd, status="inProgress", commandActions=[])
            params = dict(threadId="thread-fixture", turnId="turn-fixture", item=item)
            send(dict(method="item/started", params=params))
            if i in (0,2):
                Path(cwd, "result").write_text("draft\n" if i == 0 else "ready\n")
            item.update(status="failed" if code else "completed", exitCode=code)
            send(dict(method="item/completed", params=params))
            if i == 1:
                import time
                for attempt in range(500):
                    if Path(cwd, "verified").exists():
                        break
                    time.sleep(0.01)
                else:
                    raise RuntimeError("First evaluator did not capture its verdict")
        send(dict(method="turn/completed",params=dict(threadId="thread-fixture",turn=dict(id="turn-fixture",status="completed",items=[],error=None))))
"#;
    fs::write(&executable, driver).unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o700)).unwrap();
    let (cancel, server) = serve(&f).await;
    codex::run(
        &f.home,
        &f.repo,
        codex::RunOptions {
            executable: executable.to_str().unwrap(),
            allow_untested: false,
            resume: None,
            model: None,
            timeout: Duration::from_secs(20),
            task: "build recovery",
        },
        &cancel,
    )
    .await
    .unwrap();
    let episodes = &f.cli(&["episodes", "list"], 0)["result"]["episodes"];
    assert_eq!(episodes.as_array().unwrap().len(), 2, "{episodes}");
    assert_eq!(episodes[0]["classification"], "candidate", "{episodes}");
    cancel.cancel();
    server.await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn package_manager_pair_needs_review_and_never_installs_packages() {
    let f = Fixture::new();
    fs::write(
        f.repo.join("Makefile"),
        "test:\n\t@grep -qx ready ignored.txt\n",
    )
    .unwrap();
    fs::write(f.repo.join("pnpm-workspace.yaml"), "packages: []\n").unwrap();
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "workspace"]);
    approve(&f);
    let (cancel, server) = serve(&f).await;
    start(&f, "writer").await;
    for (command, product, passed) in [
        ("npm install", "draft", false),
        ("pnpm install", "ready", true),
    ] {
        let body =
            json!({"tool_name":"Bash","tool_input":{"command":command},"tool_use_id":product});
        event(&f, "writer", "PreToolUse", body.clone()).await;
        fs::write(f.repo.join("ignored.txt"), product).unwrap();
        event(&f, "writer", "PostToolUse", body).await;
        tool(
            &f,
            &format!("check-{product}"),
            "Bash",
            json!({"command":CHECK}),
            passed,
        )
        .await;
    }
    let episodes = &f.cli(&["episodes", "list"], 0)["result"]["episodes"];
    assert_eq!(episodes[0]["classification"], "candidate", "{episodes}");
    assert_eq!(f.cli(&["status"], 0)["counts"]["learning"]["verified"], 0);
    cancel.cancel();
    server.await.unwrap();
}
