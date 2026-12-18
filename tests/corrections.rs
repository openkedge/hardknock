// SPDX-License-Identifier: Apache-2.0
mod support;
use hardknock::reflection::correction::{
    BuildSystem, CorrectionDetector, Detector, GeneratedFile, PackageManager,
};
use serde_json::Value;
use std::fs;
use support::{Fixture, git};

#[test]
fn generated_file_demo_is_offline_and_does_not_open_the_configured_home() {
    let f = Fixture::new();
    fs::write(f.repo.join("uncommitted"), "leave me alone").unwrap();
    let result = f.cli(&["demo"], 0);
    assert_eq!(result["baseline"], "failure");
    assert_eq!(result["correction"], "success");
    assert_eq!(result["replay"], "supports_hypothesis");
    assert_eq!(result["consumer"], "success");
    assert_eq!(result["unrelated_matches"], 0);
    let benchmark = f.cli(&["benchmark", "transfer"], 0);
    assert_eq!(benchmark["result"]["repeat_failure_avoided"], true);
    assert_eq!(benchmark["result"]["other_repository_matches"], 0);
    assert!(!f.home.exists());
    assert_eq!(
        fs::read_to_string(f.repo.join("uncommitted")).unwrap(),
        "leave me alone"
    );
}

#[test]
fn detectors_abstain_on_unrelated_or_compound_actions() {
    let markers = vec![
        "pnpm-workspace.yaml".into(),
        "Makefile".into(),
        "Cargo.toml".into(),
    ];
    assert_eq!(
        PackageManager.detect(&markers, "npm install", "pnpm install"),
        Some(Detector::PackageManager)
    );
    assert_eq!(
        PackageManager.detect(&[], "npm install", "pnpm install"),
        None
    );
    assert_eq!(
        PackageManager.detect(&markers, "npm install", "pnpm install; echo ok"),
        None
    );
    assert_eq!(
        BuildSystem.detect(&markers, "cargo build", "make build"),
        Some(Detector::BuildSystem)
    );
    assert_eq!(BuildSystem.detect(&[], "cargo build", "make build"), None);
    for bad in [
        "cp x templates/different.j2",
        "cp x ../templates/a.j2",
        "cp y templates/a.j2",
        "cp x templates/a.j2; true",
    ] {
        assert_eq!(GeneratedFile.detect(&[], "cp x generated/a.py", bad), None);
    }
}

fn make_project() -> Fixture {
    let f = Fixture::new();
    fs::write(
        f.repo.join("Makefile"),
        "default:\n\t@echo wrong > result\nbuild:\n\t@echo right > result\n",
    )
    .unwrap();
    fs::create_dir_all(f.repo.join(".hardknock/lessons")).unwrap();
    fs::write(
        f.repo.join(".hardknock/lessons/team.json"),
        "untrusted team text",
    )
    .unwrap();
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "build targets"]);
    f
}
const TASK: &str = "Build project private-task-123";
const CHECK: &str = "grep -qx right result";
fn attempt(f: &Fixture, script: &str, check: &str, code: i32) -> Value {
    f.cli(
        &[
            "run",
            "--script",
            script,
            "--check",
            check,
            "--with-experience",
            TASK,
        ],
        code,
    )
}

#[test]
fn build_correction_requires_equal_checks_and_opt_in() {
    let f = make_project();
    attempt(&f, "make", CHECK, 1);
    assert!(attempt(&f, "make build", "test -f result", 0)["lesson"].is_null());
    f.cli(
        &[
            "run",
            "--script",
            "make",
            "--check",
            CHECK,
            "--no-experience",
            TASK,
        ],
        1,
    );
    assert!(attempt(&f, "make build", CHECK, 0)["lesson"].is_null());
    assert_eq!(
        f.cli(&["lessons", "list"], 0)["lessons"],
        serde_json::json!([])
    );
}

#[test]
fn checked_correction_needs_replay_and_revision_bound_review() {
    let f = make_project();
    f.cli(&["init"], 0);
    let failure = attempt(&f, "make", CHECK, 1);
    let corrected = attempt(&f, "make build", CHECK, 0);
    let lesson = &corrected["lesson"];
    let id = lesson["id"].as_str().unwrap();
    assert_eq!(lesson["status"], "candidate");
    assert_eq!(lesson["source_experience"], failure["experience"]["id"]);
    assert_eq!(
        lesson["trigger"]["corrected"],
        corrected["experience"]["id"]
    );
    assert_eq!(lesson["trigger"]["detector"]["kind"], "build_system");
    assert!(corrected["experiment"].is_null());
    let search = |task: &str, action: &str| {
        f.cli(
            &[
                "lessons",
                "search",
                "--task",
                task,
                "--action",
                action,
                "--min-relevance",
                "0",
            ],
            0,
        )["report"]["matches"]
            .clone()
    };
    assert_eq!(search(TASK, "make"), serde_json::json!([]));
    assert!(
        !f.command()
            .args(["lessons", "review", id])
            .output()
            .unwrap()
            .status
            .success()
    );
    let tested = f.cli(&["experiment", "run", "--lesson", id], 0);
    assert_eq!(tested["lesson"]["status"], "counterfactually_supported");
    assert_eq!(search("another task", "make")[0]["lesson"]["id"], id);
    assert_eq!(search(TASK, "make --help"), serde_json::json!([]));
    let found = f.cli(&["lessons", "search", "--task", TASK], 0);
    assert_eq!(found["report"]["matches"][0]["lesson"]["id"], id);
    let review = f.cli(&["lessons", "review", id], 0);
    let digest = review["result"]["review_digest"].as_str().unwrap();
    let report = f
        .command()
        .args(["lessons", "export", id, "--review", digest])
        .output()
        .unwrap();
    assert!(report.status.success());
    let team: Value = serde_json::from_slice(&report.stdout).unwrap();
    assert_eq!(team, review["result"]["document"]);
    for forbidden in [
        "private-task-123",
        "fixture repo",
        "grep",
        "evidence_path",
        "exp-",
        "untrusted team text",
    ] {
        assert!(!team.to_string().contains(forbidden));
    }
    assert!(
        !f.command()
            .args([
                "lessons",
                "export",
                id,
                "--format",
                "kedgespec",
                "--review",
                digest
            ])
            .output()
            .unwrap()
            .status
            .success()
    );
    let spec = f.cli(&["lessons", "review", id, "--format", "kedgespec"], 0);
    assert_eq!(
        spec["result"]["document"]["tenets"][0]["prefer"],
        "fact.uses_make_build"
    );
    f.cli(&["experiment", "run", "--lesson", id], 0);
    assert!(
        !f.command()
            .args(["lessons", "export", id, "--review", digest])
            .output()
            .unwrap()
            .status
            .success()
    );
    f.cli(&["lessons", "quarantine", id, "--reason", "review"], 0);
    assert!(
        !f.command()
            .args(["lessons", "review", id])
            .output()
            .unwrap()
            .status
            .success()
    );
    f.assert_source_unchanged();
}
