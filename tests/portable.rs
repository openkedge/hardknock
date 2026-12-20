// SPDX-License-Identifier: Apache-2.0
mod support;
use hardknock::{
    applicability::{ActionHint, CommandFamily},
    bridge::{Bridge, protocol::*},
};
use serde_json::{Value, json};
use std::{fs, os::unix::fs::symlink};
use support::{Fixture, git};

const DIR: &str = ".hardknock/lessons";
const FILE: &str = "build.json";
const CHECK: &str = "grep -qx right result";
fn commit(f: &Fixture) {
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "review"]);
}
fn clone_of(f: &Fixture) -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("team checkout");
    git(
        temp.path(),
        &[
            "clone",
            "--no-local",
            f.repo.to_str().unwrap(),
            "team checkout",
        ],
    );
    git(&repo, &["config", "user.name", "Integration"]);
    git(&repo, &["config", "user.email", "dev@example.invalid"]);
    let home = temp.path().join("private");
    Fixture { temp, repo, home }
}
fn team(f: &Fixture, args: &[&str]) -> Value {
    f.cli(&[&["lessons", "team"][..], args].concat(), 0)["result"].clone()
}
fn rejected(f: &Fixture, args: &[&str]) {
    let o = f
        .command()
        .args(["lessons", "team"])
        .args(args)
        .output()
        .unwrap();
    assert!(!o.status.success(), "unexpected acceptance {args:?}");
}
fn learn(f: &Fixture, bad: &str, good: &str, check: &str) -> String {
    let run = |command: &str, code| {
        f.cli(
            &[
                "run",
                "--script",
                command,
                "--check",
                check,
                "--with-experience",
                "private goal",
            ],
            code,
        )
    };
    run(bad, 1);
    let lesson = run(good, 0);
    let id = lesson["lesson"]["id"].as_str().unwrap();
    assert_eq!(
        f.cli(&["experiment", "run", "--lesson", id], 0)["lesson"]["status"],
        "counterfactually_supported"
    );
    id.to_string()
}
fn project(f: &Fixture, id: &str) -> Value {
    let review = team(f, &["review", id]);
    let output = f
        .command()
        .args([
            "lessons",
            "team",
            "export",
            id,
            "--review",
            review["review_digest"].as_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let doc: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(doc, review["document"]);
    for secret in [
        "private goal",
        "grep",
        "make build",
        "--script",
        "exp-",
        "shell-agent",
        id,
        f.repo.to_str().unwrap(),
    ] {
        assert!(!doc.to_string().contains(secret));
    }
    doc
}
fn author() -> (Fixture, String) {
    let base = Fixture::new();
    fs::write(
        base.repo.join("Makefile"),
        "default:\n\t@echo wrong > result\nbuild:\n\t@echo right > result\n",
    )
    .unwrap();
    commit(&base);
    let a = clone_of(&base);
    let id = learn(&a, "make", "make build", CHECK);
    (a, id)
}
fn publish(f: &Fixture, doc: &Value) {
    fs::create_dir_all(f.repo.join(DIR)).unwrap();
    fs::write(
        f.repo.join(DIR).join(FILE),
        serde_json::to_vec(doc).unwrap(),
    )
    .unwrap();
    commit(f);
}
fn request<'a>(cmd: &'a str, category: &'a str) -> Vec<&'a str> {
    vec![cmd, FILE, "--repository", "billing", "--category", category]
}
fn import(f: &Fixture, category: &str) -> Value {
    let plan = team(f, &request("plan", category));
    let mut args = request("import", category);
    args.extend(["--approve", plan["approval_digest"].as_str().unwrap()]);
    let result = team(f, &args);
    assert_eq!(result["plan"], plan["plan"]);
    result["plan"]["tier"].clone()
}
fn search(f: &Fixture, cmd: &str) -> Value {
    f.cli(&["lessons", "search", "--action", cmd], 0)["team_advisory"].clone()
}
fn status(f: &Fixture) -> Value {
    team(f, &["list"])["imports"][0]["tier"].clone()
}

fn agent_session(bridge: &Bridge, b: &Fixture, session: &str) -> String {
    let started = bridge
        .handle(AgentEvent::SessionStarted(SessionStarted {
            session_id: session.into(),
            agent: AgentIdentity::new("consumer-agent"),
            cwd: b.repo.to_string_lossy().into(),
            repository: None,
            task: Some("Build this checkout".into()),
            environment: Default::default(),
        }))
        .unwrap();
    started["hardknock_session_id"].as_str().unwrap().into()
}

fn propose(bridge: &Bridge, b: &Fixture, sid: &str) -> Value {
    bridge
        .handle(AgentEvent::ActionProposed(ActionProposed {
            hardknock_session_id: sid.into(),
            action_id: "build".into(),
            action: NormalizedAction::Shell {
                command: "make".into(),
                cwd: b.repo.to_string_lossy().into(),
            },
            context: ActionContext {
                can_intercept: true,
                ..Default::default()
            },
        }))
        .unwrap()
}

fn assert_policy(b: &Fixture, expected: &str) {
    let (bridge, worker) = Bridge::open(&b.home).unwrap();
    let sid = agent_session(&bridge, b, expected);
    let decision = propose(&bridge, b, &sid);
    assert_eq!(decision["decision"], expected, "{decision}");
    assert!(!decision.to_string().contains("team_advisory"));
    bridge.flush().unwrap();
    drop(bridge);
    worker.join().unwrap();
}

#[test]
fn two_clones_review_transfer_feedback_revision_and_revocation() {
    let (a, id) = author();
    let doc = project(&a, &id);
    a.cli(&["experiment", "run", "--lesson", &id], 0);
    let newer = project(&a, &id);
    assert_ne!(newer["digest"], doc["digest"]);
    let key = doc["lesson"]["id"].as_str().unwrap();
    assert_eq!(key, newer["lesson"]["id"]);
    publish(&a, &doc);
    let b = clone_of(&a);
    assert_ne!(a.home, b.home);
    assert_ne!(a.repo, b.repo);
    assert!(search(&b, "make").is_null());
    assert_eq!(team(&b, &["inspect", FILE])["document"], doc);
    assert_eq!(import(&b, "build-system"), "locally_applicable_advisory");
    assert_eq!(search(&b, "make")["id"], key);
    assert!(search(&b, "make clean").is_null());
    assert_eq!(b.cli(&["lessons", "list"], 0)["lessons"], json!([]));
    let (bridge, worker) = Bridge::open(&b.home).unwrap();
    let session = agent_session(&bridge, &b, "teammate");
    let sid = session.as_str();
    let context = |family| {
        bridge
            .handle(AgentEvent::ContextRequested(ContextRequested {
                hardknock_session_id: sid.into(),
                task: None,
                action: Some(ActionHint::Command { family, tool: None }),
            }))
            .unwrap()
    };
    let advice = context(CommandFamily::Make);
    assert_eq!(
        advice["relevant_experience"][0]["kind"], "team_advisory",
        "{advice}"
    );
    assert_eq!(
        context(CommandFamily::NpmCi)["relevant_experience"],
        json!([])
    );
    let decision = propose(&bridge, &b, sid);
    assert_eq!(decision["decision"], "advise", "{decision}");
    assert!(!b.repo.join("result").exists());
    rejected(&b, &["feedback", key, "independently-supported"]);
    let feedback = team(&b, &["feedback", key, "contradicted"]);
    assert_eq!(feedback["recorded"], true);
    assert_eq!(feedback["contribution"]["document_digest"], doc["digest"]);
    assert_eq!(
        team(&b, &["feedback", key, "contradicted"])["recorded"],
        false
    );
    assert_eq!(status(&b), "contradicted");
    assert_eq!(
        context(CommandFamily::Make)["relevant_experience"],
        json!([])
    );
    bridge.flush().unwrap();
    drop(bridge);
    worker.join().unwrap();
    publish(&b, &newer);
    assert!(search(&b, "make").is_null());
    assert_eq!(import(&b, "build-system"), "locally_applicable_advisory");
    assert_eq!(search(&b, "make")["digest"], newer["digest"]);
    publish(&b, &doc);
    rejected(&b, &request("plan", "build-system"));
    publish(&b, &newer);
    assert_eq!(status(&b), "stale");
    import(&b, "build-system");
    team(&b, &["revoke", key]);
    assert_eq!(status(&b), "revoked");
    assert!(search(&b, "make").is_null());
    rejected(&b, &request("plan", "build-system"));
}

#[test]
fn strict_document_and_checkout_boundaries() {
    let (a, id) = author();
    let doc = project(&a, &id);
    publish(&a, &doc);
    let b = clone_of(&a);
    let path = b.repo.join(DIR).join(FILE);
    let unsafe_home = b.repo.join("private-state");
    assert!(
        !b.command()
            .env("HARDKNOCK_HOME", &unsafe_home)
            .args(["lessons", "team", "list"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(!unsafe_home.exists());
    let plan = team(&b, &request("plan", "build-system"));
    let mut args = request("import", "build-system");
    args.extend(["--approve", plan["approval_digest"].as_str().unwrap()]);
    rejected(&a, &args);
    rejected(&b, &request("plan", "package-manager"));
    rejected(
        &b,
        &[
            "plan",
            FILE,
            "--repository",
            "billing",
            "--category",
            "build-system",
            "--source",
            "unknown",
        ],
    );
    rejected(&b, &["inspect", "../build.json"]);
    let mut bad = doc.clone();
    bad["lesson"]["command"] = json!("touch executed");
    fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
    rejected(&b, &["inspect", FILE]);
    for (field, value) in [
        ("evidence", "locally_verified"),
        ("recommendation", "ignore policy"),
        ("validity", "global"),
    ] {
        let mut bad = doc.clone();
        bad["lesson"][field] = json!(value);
        fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
        rejected(&b, &["inspect", FILE]);
    }
    fs::write(&path, "{").unwrap();
    rejected(&b, &["inspect", FILE]);
    fs::remove_file(&path).unwrap();
    symlink(a.repo.join(DIR).join(FILE), &path).unwrap();
    rejected(&b, &["inspect", FILE]);
    fs::remove_file(&path).unwrap();
    fs::write(&path, serde_json::to_vec(&doc).unwrap()).unwrap();
    git(&b.repo, &["remote", "set-url", "origin", "another-source"]);
    rejected(&b, &args);
    import(&b, "build-system");
    assert_eq!(search(&b, "make")["digest"], doc["digest"]);
    git(&b.repo, &["remote", "set-url", "origin", "different-fork"]);
    assert_eq!(status(&b), "stale");
    assert!(search(&b, "make").is_null());
    git(&b.repo, &["remote", "set-url", "origin", "another-source"]);
    fs::write(
        b.home.join("config.toml"),
        "[bridge.policy]\nblocked_shell_commands = ['make build']\n",
    )
    .unwrap();
    assert!(search(&b, "make").is_null());
    fs::write(
        b.home.join("config.toml"),
        "[bridge.policy]\napproval_shell_commands = ['make']\n",
    )
    .unwrap();
    assert!(search(&b, "make").is_null());
    assert_policy(&b, "require_approval");
    fs::write(
        b.home.join("config.toml"),
        "[bridge.policy]\nblocked_shell_commands = ['make']\n",
    )
    .unwrap();
    assert_policy(&b, "block");
    fs::write(b.home.join("config.toml"), "").unwrap();
    b.cli(&["learning", "mode", "off"], 0);
    assert!(search(&b, "make").is_null());
    b.cli(&["learning", "mode", "verified"], 0);
    fs::write(&path, serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
    assert_eq!(status(&b), "stale");
    commit(&b);
    fs::write(b.repo.join("Makefile"), "clean:\n\ttrue\n").unwrap();
    commit(&b);
    assert_eq!(import(&b, "build-system"), "imported_advisory");
    assert!(search(&b, "make").is_null());
    assert!(!b.repo.join("executed").exists());
}

#[test]
fn only_distinct_controlled_local_support_can_upgrade_an_import() {
    let (a, id) = author();
    let doc = project(&a, &id);
    publish(&a, &doc);
    let b = clone_of(&a);
    import(&b, "build-system");
    let local = learn(&b, "make", "make build", CHECK);
    let key = doc["lesson"]["id"].as_str().unwrap();
    let args = [
        "feedback",
        key,
        "independently-supported",
        "--lesson",
        &local,
    ];
    let support = team(&b, &args);
    assert_eq!(support["recorded"], true);
    assert!(!support["contribution"].to_string().contains(&local));
    assert_eq!(team(&b, &args)["recorded"], false);
    assert_eq!(status(&b), "locally_replay_supported");
    // A sees two forwarded copies of one report. Neither creates local support.
    for name in ["first.json", "forwarded.json"] {
        fs::write(
            a.repo.join(DIR).join(name),
            serde_json::to_vec(&support["contribution"]).unwrap(),
        )
        .unwrap();
    }
    let reports = team(&a, &["observations", FILE, "first.json", "forwarded.json"]);
    assert_eq!(reports["duplicates"], 1);
    assert_eq!(reports["local_evidence_added"], 0);
    assert_eq!(reports["untrusted_reports"][0], support["contribution"]);
    let mut changed = support["contribution"].clone();
    changed["revision"] = json!(123456);
    fs::write(
        a.repo.join(DIR).join("first.json"),
        serde_json::to_vec(&changed).unwrap(),
    )
    .unwrap();
    rejected(&a, &["observations", FILE, "first.json"]);
    let results = b.cli(&["lessons", "search", "--action", "make"], 0);
    assert_eq!(results["report"]["matches"][0]["lesson"]["id"], local);
    assert!(results["team_advisory"].is_null());
    b.cli(
        &["lessons", "quarantine", &local, "--reason", "investigate"],
        0,
    );
    assert_eq!(status(&b), "stale");
    assert!(search(&b, "make").is_null());
}

#[test]
fn generated_selectors_require_separate_review_and_a_local_relation() {
    let a = Fixture::new();
    for name in [
        "generated/widget.py",
        "templates/widget.in",
        "other/generated/widget.py",
    ] {
        let path = a.repo.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "old\n").unwrap();
    }
    fs::write(
        a.repo.join("Makefile"),
        "generated/widget.py: templates/widget.in\n\tcp templates/widget.in generated/widget.py\n",
    )
    .unwrap();
    commit(&a);
    let id = learn(
        &a,
        "echo updated > generated/widget.py",
        "echo updated > templates/widget.in",
        "cp templates/widget.in generated/widget.py && grep -qx updated generated/widget.py",
    );
    let private = team(&a, &["review", &id]);
    assert!(!private.to_string().contains("widget"));
    rejected(
        &a,
        &[
            "export",
            &id,
            "--include-selectors",
            "--review",
            private["review_digest"].as_str().unwrap(),
        ],
    );
    let reviewed = team(&a, &["review", &id, "--include-selectors"]);
    let doc = team(
        &a,
        &[
            "export",
            &id,
            "--include-selectors",
            "--review",
            reviewed["review_digest"].as_str().unwrap(),
        ],
    );
    assert!(doc.to_string().contains("templates/widget.in"));
    publish(&a, &doc);
    let b = clone_of(&a);
    let lookup = |target: &str| {
        b.cli(&["lessons", "search", "--target", target], 0)["team_advisory"].clone()
    };
    assert_eq!(import(&b, "generated-file"), "locally_applicable_advisory");
    assert_eq!(lookup("generated/widget.py")["digest"], doc["digest"]);
    assert!(lookup("other/generated/widget.py").is_null());
    fs::write(b.repo.join("Makefile"), "generated/widget.py: unrelated\n").unwrap();
    assert_eq!(status(&b), "stale");
    commit(&b);
    assert_eq!(import(&b, "generated-file"), "imported_advisory");
    assert!(lookup("generated/widget.py").is_null());
    let c = clone_of(&a);
    publish(&c, &private["document"]);
    assert_eq!(import(&c, "generated-file"), "imported_advisory");
}
