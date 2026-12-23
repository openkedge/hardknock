// SPDX-License-Identifier: Apache-2.0
mod support;
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};
use support::{Fixture, git};

fn project() -> Fixture {
    let f = Fixture::new();
    fs::write(f.repo.join("Makefile"),"default:\n\t@echo draft > result\nbuild:\n\t@echo ready > result\ntest:\n\t@touch unexpected\n").unwrap();
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "project"]);
    f
}

fn pair(f: &Fixture, check: &str) -> Value {
    let attempt = |script: &str, code| {
        f.cli(
            &[
                "run",
                "--with-experience",
                "--script",
                script,
                "--check",
                check,
                "Build project",
            ],
            code,
        )
    };
    attempt("make", 1);
    attempt("make build", 0)["lesson"].clone()
}
const CHECK: &str = "grep -qx ready result";

#[test]
fn initialization_is_repeatable_and_never_runs_repository_commands() {
    let f = project();
    fs::create_dir(f.repo.join(".hardknock")).unwrap();
    fs::write(
        f.repo.join(".hardknock/config.toml"),
        "[bridge.evaluators]\nproject=['touch unexpected']\n",
    )
    .unwrap();
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "untrusted verifier"]);
    let first = f.cli(&["connections"], 0);
    assert!(first["result"]["binary"].is_string());
    assert!(!f.home.exists());
    let init = f.cli(&["init"], 0);
    assert_eq!(init["counts"]["project"]["verification"], "unconfigured");
    assert_eq!(
        init["counts"]["project"]["suggested_checks"],
        json!(["make test"])
    );
    assert_eq!(init, f.cli(&["init"], 0));
    assert_eq!(init["counts"]["learning"]["sessions"], 0);
    assert_eq!(init["counts"]["learning"]["review_items"], 0);
    let preview = f.cli(&["learning", "verify", "--check", "make test"], 0);
    assert_eq!(preview["result"]["approved"], false);
    let token = preview["result"]["approval_digest"].as_str().unwrap();
    assert!(
        !f.command()
            .args([
                "learning",
                "verify",
                "--check",
                "touch unexpected",
                "--approve",
                token
            ])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(
        f.cli(
            &[
                "learning",
                "verify",
                "--check",
                "make test",
                "--approve",
                token
            ],
            0
        )["result"]["approved"],
        true
    );
    assert_eq!(
        f.cli(&["init"], 0)["counts"]["project"]["verification"],
        "approved"
    );
    fs::write(f.repo.join("Makefile"), "test:\n\t@touch unexpected\n").unwrap();
    git(&f.repo, &["commit", "-am", "change configuration"]);
    assert_eq!(
        f.cli(&["init"], 0)["counts"]["project"]["verification"],
        "stale"
    );
    assert_eq!(f.cli(&["learning", "revoke"], 0)["result"]["removed"], true);
    assert!(!f.repo.join("unexpected").exists());
    f.assert_source_unchanged();
}

#[test]
fn two_command_connection_is_reversible_and_preserves_existing_settings() {
    let f = project();
    let user = f.temp.path().join("user");
    let bin = user.join("bin");
    let agent = user.join(".claude");
    for path in [&user, &bin, &agent] {
        fs::create_dir(path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let file = agent.join("settings.json");
    fs::write(&file,r#"{"model":"custom","hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":"echo keep"}]}]}}"#).unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
    symlink("/usr/bin/true", bin.join("claude")).unwrap();
    let call = |args: &[&str]| {
        let output = f
            .command()
            .env("HOME", &user)
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        assert!(
            matches!(output.status.code(), Some(0 | 1)),
            "{args:?} {output:?}"
        );
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let connect = ["connect", "--agent", "claude", "--mode", "ci"];
    let begin = std::time::Instant::now();
    call(&["init"]);
    call(&connect);
    println!("fixture_connect_ms={}", begin.elapsed().as_millis());
    let connections = call(&["connections"]);
    assert_eq!(
        connections["result"]["agents"][0]["state"],
        "adapter installed"
    );
    assert_eq!(
        connections["result"]["binary"],
        connections["result"]["managed_binary"]
    );
    call(&connect);
    let read = || serde_json::from_slice::<Value>(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(read()["hooks"]["PreToolUse"].as_array().unwrap().len(), 2);
    call(&["disconnect"]);
    assert_eq!(read()["model"], "custom");
    assert_eq!(read()["hooks"]["PreToolUse"].as_array().unwrap().len(), 1);
    assert_eq!(
        call(&["connections"])["result"]["agents"][0]["state"],
        "disconnected"
    );
    assert_eq!(call(&["status"])["counts"]["learning"]["sessions"], 0);
    assert!(f.home.join("hardknock.db").exists());
}

#[test]
fn quiet_review_groups_repetitions_and_distinguishes_changed_evidence() {
    let f = project();
    let inbox = || f.cli(&["learning", "inbox"], 0)["result"]["items"].clone();
    let fail = || {
        f.cli(
            &[
                "run",
                "--script",
                "make",
                "--check",
                CHECK,
                "--with-experience",
                "Build project",
            ],
            1,
        )
    };
    fail();
    fail();
    assert_eq!(inbox(), json!([]));
    let first = pair(&f, CHECK);
    let id = first["id"].as_str().unwrap();
    pair(&f, CHECK);
    let items = inbox();
    assert_eq!(items.as_array().unwrap().len(), 1);
    assert_eq!(items[0]["candidate_count"], 2);
    f.cli(&["learning", "dismiss", id], 0);
    pair(&f, CHECK);
    assert_eq!(inbox(), json!([]));
    let new = pair(&f, "test -f result && grep -qx ready result");
    assert_eq!(inbox()[0]["lesson"], new["id"]);
    f.cli(&["learning", "snooze", id, "--days", "2"], 0);
    assert_eq!(inbox(), json!([]));
    f.cli(&["learning", "restore", id], 0);
    assert_eq!(inbox().as_array().unwrap().len(), 1);
    f.cli(&["learning", "suppress", id], 0);
    pair(&f, "grep -qx ready result && test -s result");
    assert_eq!(inbox(), json!([]));
    assert_eq!(f.cli(&["status"], 0)["counts"]["lessons"], 5);
    f.assert_source_unchanged();
}

#[test]
fn learning_modes_and_trial_consent_preserve_the_evidence_boundary() {
    let f = project();
    let mode = |name: &str| f.cli(&["learning", "mode", name], 0);
    for name in ["off", "observe"] {
        mode(name);
        assert!(pair(&f, CHECK).is_null());
    }
    mode("suggest");
    let lesson = pair(&f, CHECK);
    let id = lesson["id"].as_str().unwrap();
    let plan = || f.cli(&["experiment", "plan", "--lesson", id], 0)["result"].clone();
    let preview = plan();
    assert_eq!(preview, plan());
    assert_eq!(preview["plan"]["trials"][1]["command"], "make build");
    assert_eq!(preview["plan"]["capabilities"]["network_isolation"], "none");
    let run = |token: &str| {
        f.command()
            .args(["experiment", "run", "--lesson", id, "--approve", token])
            .output()
            .unwrap()
    };
    assert!(!run("stale").status.success());
    let token = preview["approval_digest"].as_str().unwrap();
    let check = f.cli(&["learning", "verify", "--check", "true"], 0);
    f.cli(
        &[
            "learning",
            "verify",
            "--check",
            "true",
            "--approve",
            check["result"]["approval_digest"].as_str().unwrap(),
        ],
        0,
    );
    assert!(!run(token).status.success());
    assert_eq!(f.cli(&["status"], 0)["counts"]["experiments"], 0);
    let result = run(plan()["approval_digest"].as_str().unwrap());
    assert!(result.status.success(), "{result:?}");
    let advice =
        || f.cli(&["lessons", "search", "--action", "make"], 0)["report"]["matches"].clone();
    assert_eq!(advice(), json!([]));
    mode("verified");
    assert_eq!(advice()[0]["lesson"]["id"], id);
    let summary = f.cli(&["status"], 0)["counts"]["learning"].clone();
    assert_eq!(summary["review_items"], 0);
    assert_eq!(summary["verified"], 1);
    assert_eq!(summary["followed"], 0);
    mode("off");
    assert_eq!(advice(), json!([]));
    f.assert_source_unchanged();
}

#[test]
fn connection_diagnostics_only_observe_pending_recovery() {
    use std::os::unix::ffi::OsStrExt;
    let f = project();
    let home = f.temp.path().canonicalize().unwrap().join("data");
    let identity = blake3::hash(home.as_os_str().as_bytes()).to_hex();
    let recovery = home
        .parent()
        .unwrap()
        .join(format!(".hardknock-setup-{}.recovery", &identity[..24]));
    fs::create_dir(&recovery).unwrap();
    fs::write(recovery.join("partial"), "pending").unwrap();
    assert_eq!(
        f.cli(&["connections"], 0)["result"]["recovery_pending"],
        true
    );
    assert_eq!(
        fs::read_to_string(recovery.join("partial")).unwrap(),
        "pending"
    );
    assert!(!home.exists());
}

#[test]
fn changing_a_direct_verifier_script_invalidates_approval_without_running_it() {
    let f = project();
    let path = f.repo.join("check.sh");
    fs::write(&path, "touch unexpected\n").unwrap();
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "verifier"]);
    let check = "sh ./check.sh";
    let plan = f.cli(&["learning", "verify", "--check", check], 0);
    let token = plan["result"]["approval_digest"].as_str().unwrap();
    f.cli(
        &["learning", "verify", "--check", check, "--approve", token],
        0,
    );
    fs::write(path, "touch unexpected2\n").unwrap();
    assert_eq!(
        f.cli(&["status"], 0)["counts"]["project"]["verification"],
        "stale"
    );
    assert!(!f.repo.join("unexpected").exists() && !f.repo.join("unexpected2").exists());
}
