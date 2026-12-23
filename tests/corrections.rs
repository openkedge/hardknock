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

#[test]
fn labeled_structural_retrieval() {
    use hardknock::{
        bridge::cache::ExperienceHotCache,
        core::{EnvironmentMode, LessonId},
        dojo::capture_state,
        experience::ExperienceContext,
        lesson::ActionPattern,
        store::Store,
    };
    let mut f = Fixture::new();
    let output = "generated/client.py";
    let template = "templates/client.in";
    for path in [output, template, "generated/other.py"] {
        fs::create_dir_all(f.repo.join(path).parent().unwrap()).unwrap();
        fs::write(f.repo.join(path), "old\n").unwrap();
    }
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "generation"]);
    let check = "cp templates/client.in generated/client.py && grep -qx new generated/client.py";
    attempt(&f, "echo new > generated/client.py", check, 1);
    let lesson = attempt(&f, "echo new > templates/client.in", check, 0);
    let id = lesson["lesson"]["id"].as_str().unwrap();
    f.cli(&["experiment", "run", "--lesson", id], 0);
    let mut rows = vec![];
    let mut record = |label: &'static str, positive: bool, scope: bool, matches: Value| {
        let matches = matches.as_array().unwrap();
        let bytes = matches
            .iter()
            .map(|m| serde_json::to_vec(m).unwrap().len())
            .sum::<usize>();
        rows.push((label, positive, scope, !matches.is_empty(), bytes));
    };
    let search = |f: &Fixture, task: &str, path: Option<&str>| {
        let mut args = vec!["lessons", "search", "--task", task];
        if let Some(p) = path {
            args.extend(["--target", p]);
        }
        f.cli(&args, 0)["report"]["matches"].clone()
    };
    record(
        "paraphrase",
        true,
        false,
        search(&f, "Regenerate `generated/client.py`.", None),
    );
    record(
        "explicit target",
        true,
        false,
        search(&f, "refresh", Some(output)),
    );
    record(
        "similar file",
        false,
        true,
        search(&f, "", Some("generated/other.py")),
    );
    record(
        "explicit override",
        false,
        true,
        search(&f, output, Some(template)),
    );
    record(
        "ambiguous task",
        false,
        false,
        search(&f, "edit generated/client.py and generated/other.py", None),
    );
    record(
        "vague task",
        false,
        false,
        search(&f, "regenerate the client", None),
    );
    let ctx = |f: &Fixture| {
        let state = capture_state(&f.repo).unwrap();
        ExperienceContext::capture(&state, &state.repo_path, EnvironmentMode::Inherited).unwrap()
    };
    let mut cache = ExperienceHotCache::load(&Store::open(&f.home).unwrap()).unwrap();
    let hot = |cache: &ExperienceHotCache, f: &Fixture, target: &str| {
        serde_json::to_value(cache.retrieve(
            &ctx(f),
            "",
            vec![ActionPattern::FileOperation {
                pattern: target.into(),
            }],
        ))
        .unwrap()
    };
    record("fresh cache", true, false, hot(&cache, &f, output));
    let mut duplicate = cache.lessons[0].clone();
    let basis = cache.freshness[&duplicate.id].clone();
    duplicate.id = LessonId::new();
    cache.freshness.insert(duplicate.id.clone(), basis);
    cache.lessons.push(duplicate);
    let one = hot(&cache, &f, output);
    assert_eq!(one.as_array().unwrap().len(), 1);
    record("deduplicated", true, false, one);
    cache.development.max_redundant_lessons = 1;
    assert_eq!(hot(&cache, &f, output).as_array().unwrap().len(), 2);
    cache.development.max_redundant_lessons = 0;
    let diagnose = |cache: &ExperienceHotCache| {
        let mut codes = vec![];
        let found = cache.retrieve_with_diagnostics(
            &ctx(&f),
            "",
            vec![ActionPattern::FileOperation {
                pattern: output.into(),
            }],
            |code| codes.push(code),
        );
        assert!(found.is_empty());
        codes
    };
    use hardknock::applicability::Reason;
    cache.context_bytes = 1;
    assert_eq!(diagnose(&cache), vec![Reason::ContextBudget; 2]);
    assert_eq!(hot(&cache, &f, output), serde_json::json!([]));
    cache.context_bytes = 32768;
    cache.lessons[1].prefer = Some(ActionPattern::shell("echo new > templates/conflicting.in"));
    cache.development.max_lessons = 1;
    assert_eq!(diagnose(&cache), vec![Reason::ConflictingAdvice; 2]);
    record(
        "conflict before truncation",
        false,
        true,
        hot(&cache, &f, output),
    );
    let mut other = Fixture::new();
    other.home = f.home.clone();
    fs::create_dir(other.repo.join("generated")).unwrap();
    fs::write(other.repo.join(output), "old\n").unwrap();
    git(&other.repo, &["add", "."]);
    git(&other.repo, &["commit", "-m", "similar"]);
    record(
        "same filename unrelated repository",
        false,
        true,
        search(&other, "", Some(output)),
    );
    let bind = ["lessons", "bind", id, "--repository", "sdk"];
    assert!(
        !other
            .command()
            .args(bind)
            .output()
            .unwrap()
            .status
            .success()
    );
    let original = f.repo.clone();
    let clone = f.temp.path().join("relocated");
    git(
        &original,
        &["clone", "--quiet", ".", clone.to_str().unwrap()],
    );
    f.repo = clone;
    record("unbound clone", false, true, search(&f, "", Some(output)));
    f.cli(&bind, 0);
    record("bound clone", true, false, search(&f, "", Some(output)));
    git(
        &f.repo,
        &["remote", "set-url", "origin", "file:///local/fork"],
    );
    record("changed origin", false, true, search(&f, "", Some(output)));
    git(&f.repo, &["remote", "remove", "origin"]);
    record("missing origin", false, true, search(&f, "", Some(output)));
    git(
        &f.repo,
        &["config", "user.email", "fixture@example.invalid"],
    );
    git(&f.repo, &["config", "user.name", "Test"]);
    fs::create_dir(f.repo.join("payments")).unwrap();
    let target = "payments/sdk.py";
    let src = "payments/source.in";
    git(&f.repo, &["mv", output, target]);
    git(&f.repo, &["mv", template, src]);
    git(&f.repo, &["commit", "-m", "rename"]);
    record(
        "unreviewed rename",
        false,
        true,
        search(&f, "", Some(target)),
    );
    let mapping = [
        "--target",
        target,
        "--template",
        src,
        "--component",
        "payments",
    ];
    let args = [&bind[..], &mapping[..]].concat();
    f.cli(&args, 0);
    let matched = search(&f, "", Some(target));
    assert_eq!(matched[0]["lesson"]["prefer"]["pattern"], src, "{matched}");
    record("reviewed rename", true, false, matched);
    record(
        "sibling project",
        false,
        true,
        search(&f, "", Some("shipping/sdk.py")),
    );
    let bound = ExperienceHotCache::load(&Store::open(&f.home).unwrap()).unwrap();
    record("mapped fresh cache", true, false, hot(&bound, &f, target));
    f.cli(&[&args[..], &["--tool", "pnpm=9"]].concat(), 0);
    record(
        "missing tool fact",
        false,
        true,
        search(&f, "", Some(target)),
    );
    let versioned = ExperienceHotCache::load(&Store::open(&f.home).unwrap()).unwrap();
    let mut facts = ctx(&f);
    let mut query = |version: &str| {
        facts
            .environment
            .facts
            .insert("version:pnpm".into(), version.into());
        serde_json::to_value(versioned.retrieve(
            &facts,
            "",
            vec![ActionPattern::FileOperation {
                pattern: target.into(),
            }],
        ))
        .unwrap()
    };
    record("matching tool version", true, false, query("9"));
    record("wrong tool version", false, true, query("10"));
    f.cli(&["lessons", "unbind", id], 0);
    record("revoked", false, true, search(&f, "", Some(target)));
    f.repo = f.temp.path().join("worktree");
    git(
        &original,
        &[
            "worktree",
            "add",
            "--detach",
            f.repo.to_str().unwrap(),
            "HEAD",
        ],
    );
    f.cli(&bind, 0);
    record(
        "reviewed worktree",
        true,
        false,
        search(&f, "", Some(output)),
    );
    let build = make_project();
    attempt(&build, "make", CHECK, 1);
    let result = attempt(&build, "make build", CHECK, 0);
    let id = result["lesson"]["id"].as_str().unwrap();
    build.cli(&["experiment", "run", "--lesson", id], 0);
    let command = |cmd: &str| {
        build.cli(&["lessons", "search", "--task", TASK, "--action", cmd], 0)["report"]["matches"]
            .clone()
    };
    record("build proposal", true, false, command(" make "));
    record("different target", false, true, command("make clean"));
    record("unrelated command", false, false, command("npm remove foo"));
    record("compound shell", false, true, command("make && make clean"));
    let build_cache = ExperienceHotCache::load(&Store::open(&build.home).unwrap()).unwrap();
    let mut changed = ctx(&build);
    changed
        .environment
        .facts
        .insert("marker:Makefile".into(), "different".into());
    record(
        "marker content changed",
        false,
        true,
        serde_json::to_value(build_cache.retrieve(
            &changed,
            TASK,
            vec![ActionPattern::shell("make")],
        ))
        .unwrap(),
    );
    fs::write(build.repo.join("Makefile"), "clean:\n\t@true\n").unwrap();
    git(&build.repo, &["commit", "-am", "changed build"]);
    record("stale build marker", false, true, command("make"));
    let tp = rows.iter().filter(|r| r.1 && r.3).count();
    let fp = rows.iter().filter(|r| !r.1 && r.3).count();
    let pos = rows.iter().filter(|r| r.1).count();
    let violations = rows.iter().filter(|r| r.2 && r.3).count();
    let n = rows.len();
    let bytes = rows.iter().map(|r| r.4).sum::<usize>();
    println!(
        "cases={n} positives={pos} precision={:.3} recall={:.3} false_activation={:.3} abstention={:.3} scope_violations={violations} mean_bytes={:.1}",
        tp as f64 / (tp + fp) as f64,
        tp as f64 / pos as f64,
        fp as f64 / (n - pos) as f64,
        (n - tp - fp) as f64 / n as f64,
        bytes as f64 / n as f64
    );
    assert_eq!(violations, 0, "{rows:?}");
    assert_eq!((tp, fp), (pos, 0), "{rows:?}");
}

#[test]
fn matching_names_and_a_passing_template_check_do_not_establish_a_generator() {
    let f = Fixture::new();
    for path in ["generated/a.py", "templates/a.in"] {
        fs::create_dir(f.repo.join(path).parent().unwrap()).unwrap();
        fs::write(f.repo.join(path), "old\n").unwrap();
    }
    git(&f.repo, &["add", "."]);
    git(&f.repo, &["commit", "-m", "similar names"]);
    let check = "grep -qx new templates/a.in";
    attempt(&f, "echo new > generated/a.py", check, 1);
    let candidate = attempt(&f, "echo new > templates/a.in", check, 0);
    let id = candidate["lesson"]["id"].as_str().unwrap();
    f.cli(&["experiment", "run", "--lesson", id], 0);
    let report = &f.cli(&["lessons", "search", "--target", "generated/a.py"], 0)["report"];
    assert!(report["matches"].as_array().unwrap().is_empty());
    assert_eq!(report["excluded"][0]["code"], "unsupported_relationship");
    assert!(
        report["excluded"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("generator relationship")
    );
}

#[test]
fn command_families_only_normalize_horizontal_whitespace() {
    use hardknock::applicability::CommandFamily as Family;
    assert_eq!(Family::parse("  npm\t  install "), Some(Family::NpmInstall));
    assert_ne!(
        Family::parse("pnpm install"),
        Family::parse("pnpm install --frozen-lockfile")
    );
    assert_ne!(Family::parse("make"), Family::parse("make build"));
    for cmd in [
        "make clean",
        "make -C other build",
        "make build --force",
        "npm remove",
        "npm install --force",
        "npm install; true",
        "npm\ninstall",
        "cargo build --release",
    ] {
        assert!(Family::parse(cmd).is_none(), "{cmd}");
    }
}
