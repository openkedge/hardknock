// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::{
    bridge::cache::ExperienceHotCache, core::StateRef, experience::Outcome, lesson::LessonStatus,
    workflow::run_once,
};

const CHECK: &str =
    "cp templates/client.j2 generated/client.py && grep -qx 'version = 2' generated/client.py";
const GOAL: &str = "Update generated/client.py";
const DIRECT: &str = "cp change.txt generated/client.py";
const SOURCE: &str = "cp change.txt templates/client.j2";

fn request(state: &StateRef, agent: &str, script: &str) -> RunRequest {
    RunRequest {
        state: state.clone(),
        goal: GOAL.into(),
        agent: AgentIdentity {
            kind: agent.into(),
            executable: "/bin/sh".into(),
            version: None,
            model: None,
        },
        command: CommandSpec::shell(script, EnvironmentMode::Controlled),
        evaluation: EvaluationSpec {
            checks: vec![CHECK.into()],
        },
        timeout_secs: 15,
        keep: false,
        replay: Some(ReplaySpec {
            script: script.into(),
            timeout_secs: 15,
        }),
        perturbations: vec![],
        expected_fingerprint: None,
    }
}

fn project(root: &std::path::Path) -> Result<StateRef> {
    fs::create_dir_all(root.join("templates"))?;
    fs::create_dir(root.join("generated"))?;
    for path in ["templates/client.j2", "generated/client.py"] {
        fs::write(root.join(path), "version = 1\n")?;
    }
    fs::write(root.join("change.txt"), "version = 2\n")?;
    fs::write(root.join("other.py"), "# unrelated\n")?;
    for args in [
        &["init", "--template=", "-q"][..],
        &["add", "-f", "."],
        &[
            "-c",
            "user.name=Hardknock Demo",
            "-c",
            "user.email=demo@example.invalid",
            "commit",
            "--no-gpg-sign",
            "-qm",
            "Generated client",
        ],
    ] {
        let output = crate::dojo::git(root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .output()?;
        if !output.status.success() {
            return Err(Error::Git(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }
    }
    capture_state(root)
}

pub(super) async fn run(cancel: &Cancellation, benchmark: bool) -> Result<Response> {
    let temp = tempfile::tempdir()?;
    let state = project(&temp.path().join("repo"))?;
    let home = temp.path().join("private");
    let store = Store::open(&home)?;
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
    let failed =
        execute_learning_run(&store, request(&state, "demo-a", DIRECT), options(), cancel).await?;
    let passed =
        execute_learning_run(&store, request(&state, "demo-a", SOURCE), options(), cancel).await?;
    let error = || Error::Intervention("Demo could not verify the correction and its scope".into());
    let lesson = passed.lessons.first().ok_or_else(error)?;
    if failed.initial.experience.outcome != Outcome::Failure
        || passed.initial.experience.outcome != Outcome::Success
        || lesson.status != LessonStatus::Candidate
        || lesson.source_experience != failed.initial.experience.id
    {
        return Err(error());
    }
    let experiment = ExperimentEngine { store: &store }
        .execute(&lesson.id, cancel)
        .await?;
    if experiment.conclusion != ExperimentConclusion::SupportsHypothesis {
        return Err(error());
    }
    drop(store);

    // Reopen the ledger and use the same in-memory retrieval path as a new Bridge session.
    let store = Store::open(&home)?;
    let cache = ExperienceHotCache::load(&store)?;
    let context = ExperienceContext::capture(&state, &state.repo_path, EnvironmentMode::Inherited)?;
    let advice = cache.retrieve(&context, GOAL, vec![]);
    let [item] = advice.as_slice() else {
        return Err(error());
    };
    let preferred = item
        .lesson
        .prefer
        .as_ref()
        .and_then(ActionPattern::shell_script)
        .ok_or_else(error)?;
    // This offline example can only dispatch the bundled operation.
    if item.lesson.id != lesson.id || preferred != SOURCE {
        return Err(error());
    }
    let consumer = run_once(&store, request(&state, "demo-b", preferred), cancel).await?;
    let unrelated = cache.retrieve(&context, "Update other.py", vec![]);
    if consumer.experience.outcome != Outcome::Success
        || !unrelated.is_empty()
        || capture_state(&state.repo_path)? != state
    {
        return Err(error());
    }
    if benchmark {
        let control = run_once(&store, request(&state, "demo-b", DIRECT), cancel).await?;
        let other = project(&temp.path().join("clone"))?;
        let foreign =
            ExperienceContext::capture(&other, &other.repo_path, EnvironmentMode::Inherited)?;
        let foreign_matches = cache.retrieve(&foreign, GOAL, vec![]).len();
        return Ok(Response::Maintenance {
            result: serde_json::json!({
                "kind":"transfer_benchmark", "agents":"simulated", "tasks_per_arm":1,
                "stateless":control.experience.outcome, "advised":consumer.experience.outcome,
                "repeat_failure_avoided": control.experience.outcome==Outcome::Failure && consumer.experience.outcome==Outcome::Success,
                "unrelated_file_matches":unrelated.len(), "other_repository_matches":foreign_matches,
                "controlled_trials":experiment.trials.len()
            }),
        });
    }
    drop(store);
    temp.close()?;
    Ok(Response::Demo {
        baseline: failed.initial.experience.outcome,
        correction: passed.initial.experience.outcome,
        replay: experiment.conclusion,
        consumer: consumer.experience.outcome,
        unrelated_matches: unrelated.len(),
    })
}
