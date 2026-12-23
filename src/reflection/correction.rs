// SPDX-License-Identifier: Apache-2.0
//! Discover small substitutions between independently checked runs. Never
//! construct commands from output, or execute an observed script here.
use super::{CandidateHypothesis, ManualReflection, ReflectionProvider};
use crate::{
    Result,
    core::{EnvironmentMode, ExperienceId},
    experience::{Experience, Outcome},
    lesson::{HeuristicConfidence, Lesson},
    relationship::{DirectCopy, RelationshipProvider},
    store::{LessonStore, Store},
};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Trigger {
    Alias {
        script: String,
    },
    Correction {
        corrected: ExperienceId,
        detector: Detector,
        task_hash: String,
        /// Installer intent before an adapter translates it to replay operations.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        installer: Option<crate::applicability::CommandFamily>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Detector {
    GeneratedFile { output: String, template: String },
    PackageManager,
    BuildSystem,
}

impl Detector {
    pub fn advice(&self) -> &'static str {
        match self {
            Self::GeneratedFile { .. } => {
                "Edit the source template before regenerating the output."
            }
            Self::PackageManager => "Use pnpm for installation in this pnpm workspace.",
            Self::BuildSystem => "Use make build for this project.",
        }
    }
}

pub trait CorrectionDetector {
    fn detect(&self, markers: &[String], failed: &str, corrected: &str) -> Option<Detector>;

    fn detect_checked(
        &self,
        attempt: &Experience,
        failed: &str,
        corrected: &str,
    ) -> Option<Detector> {
        self.detect(&attempt.context.markers, failed, corrected)
    }
}

pub struct GeneratedFile;
pub struct PackageManager;
pub struct BuildSystem;

pub(crate) fn relative_file(path: &str) -> bool {
    path.len() <= 200
        && path.split('/').all(|part| {
            !part.is_empty()
                && !part.starts_with(['.', '-'])
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
}

fn write_pair<'a>(failed: &'a str, corrected: &'a str) -> Option<(&'a str, &'a str)> {
    // Only the destination of a simple write may change.
    let (before, output) = failed.rsplit_once(' ')?;
    let (after, template) = corrected.rsplit_once(' ')?;
    if before != after
        || !relative_file(output)
        || !relative_file(template)
        || output == template
        || !(before.strip_prefix("cp ").is_some_and(relative_file)
            || before.strip_suffix(" >").is_some_and(|cmd| {
                cmd.strip_prefix("echo ").is_some_and(relative_file)
                    || cmd.strip_prefix("cat ").is_some_and(relative_file)
            }))
    {
        return None;
    }
    Some((output, template))
}

impl CorrectionDetector for GeneratedFile {
    fn detect(&self, _: &[String], failed: &str, corrected: &str) -> Option<Detector> {
        let (output, template) = write_pair(failed, corrected)?;
        if !output
            .split('/')
            .any(|s| matches!(s, "generated" | "gen" | "__generated__"))
            || !template
                .split('/')
                .any(|s| matches!(s, "templates" | "template"))
            || Path::new(output).file_stem()? != Path::new(template).file_stem()?
        {
            return None;
        }
        Some(Detector::GeneratedFile {
            output: output.into(),
            template: template.into(),
        })
    }

    fn detect_checked(
        &self,
        attempt: &Experience,
        failed: &str,
        corrected: &str,
    ) -> Option<Detector> {
        let (output, template) = write_pair(failed, corrected)?;
        if let Some(link) = DirectCopy.observe(attempt, template, output, corrected) {
            return Some(Detector::GeneratedFile {
                output: link.derived,
                template: link.source,
            });
        }
        // Preserve conventional single-write candidates for explicit review.
        self.detect(&attempt.context.markers, failed, corrected)
    }
}

impl CorrectionDetector for PackageManager {
    fn detect(&self, markers: &[String], failed: &str, corrected: &str) -> Option<Detector> {
        (markers.iter().any(|m| m == "pnpm-workspace.yaml")
            && matches!(failed, "npm install" | "npm ci" | "yarn install")
            && matches!(corrected, "pnpm install" | "pnpm install --frozen-lockfile"))
        .then_some(Detector::PackageManager)
    }
}

impl CorrectionDetector for BuildSystem {
    fn detect(&self, markers: &[String], failed: &str, corrected: &str) -> Option<Detector> {
        let has = |file: &str| markers.iter().any(|m| m == file);
        let build = match failed {
            "cargo build" => has("Cargo.toml"),
            "npm run build" => has("package.json"),
            "go build ./..." => has("go.mod"),
            "make" => has("Makefile"),
            _ => false,
        };
        (build && has("Makefile") && corrected == "make build").then_some(Detector::BuildSystem)
    }
}

fn command(exp: &Experience) -> Option<&str> {
    if exp.experiment.is_some()
        || !exp.perturbations.is_empty()
        || !exp.relations.is_empty()
        || exp.goal.trim().is_empty()
        || exp.goal == crate::episode::UNKNOWN_TASK
        || exp.goal.contains("[REDACTED]")
        || exp.goal.contains("…[truncated]")
        || exp.starting_state.git_commit == "unversioned"
        || exp.evaluation.checks.is_empty()
        || exp.evaluation.validate().is_err()
        || exp
            .evaluation
            .spec
            .checks
            .iter()
            .any(|s| s.contains("[REDACTED]") || s.contains("…[truncated]"))
    {
        return None;
    }
    if exp.tags.iter().any(|s| s == "bridge-single-shell-v1")
        && exp.context.environment.cwd == exp.starting_state.repo_path
        && let [action] = exp.observed_actions.as_slice()
    {
        return action.action.shell_script();
    }
    if exp.tags.iter().any(|s| s == "learning-script-v1")
        && exp.context.environment.mode == EnvironmentMode::Controlled
    {
        return Some(exp.replay.as_ref()?.script.trim());
    }
    None
}

pub fn task_hash(task: &str) -> String {
    blake3::hash(task.trim().as_bytes()).to_hex().to_string()
}

pub struct CorrectionReflection<'a> {
    pub corrected: &'a Experience,
    pub detectors: &'a [&'a dyn CorrectionDetector],
}

impl ReflectionProvider for CorrectionReflection<'_> {
    fn reflect(&self, failed: &Experience) -> Result<Vec<CandidateHypothesis>> {
        let success = self.corrected;
        if failed.outcome != Outcome::Failure
            || success.outcome != Outcome::Success
            || failed.starting_state != success.starting_state
            || failed.goal != success.goal
            || failed.evaluation.spec != success.evaluation.spec
            || failed.context.environment.fingerprint != success.context.environment.fingerprint
            || failed.context.markers != success.context.markers
            || failed.created_at >= success.created_at
            || failed.replay.as_ref().map(|r| r.timeout_secs)
                != success.replay.as_ref().map(|r| r.timeout_secs)
        {
            return Ok(vec![]);
        }
        let (Some(avoid), Some(prefer)) = (command(failed), command(success)) else {
            return Ok(vec![]);
        };
        let mut matches = self
            .detectors
            .iter()
            .filter_map(|d| d.detect_checked(failed, avoid, prefer));
        let Some(detector) = matches.next() else {
            return Ok(vec![]);
        };
        if matches.next().is_some() {
            return Ok(vec![]);
        }
        let mut candidates = ManualReflection {
            claim: detector.advice().into(),
            avoid: avoid.into(),
            prefer: prefer.into(),
        }
        .reflect(failed)?;
        for h in &mut candidates {
            h.generated_by.kind = "observed-correction-v1".into();
            h.rationale = format!(
                "Required checks failed in {} and passed in {}. Compare both actions in controlled trials before recommending.",
                failed.id, success.id
            );
            h.trigger = Some(Trigger::Correction {
                corrected: success.id.clone(),
                detector: detector.clone(),
                task_hash: task_hash(&failed.goal),
                installer: if detector == Detector::PackageManager {
                    crate::applicability::CommandFamily::parse(avoid)
                } else {
                    None
                },
            });
        }
        Ok(candidates)
    }
}

pub(crate) fn discover(store: &Store, corrected: &Experience) -> Result<Option<Lesson>> {
    if !store.learning_mode()?.discovers()
        || corrected.outcome != Outcome::Success
        || command(corrected).is_none()
        || store.has_episode_lesson(&corrected.id)?
    {
        return Ok(None);
    }
    let Some(failed) = store.previous_attempt(corrected)? else {
        return Ok(None);
    };
    let provider = CorrectionReflection {
        corrected,
        detectors: &[&GeneratedFile, &PackageManager, &BuildSystem],
    };
    let Some(h) = provider.reflect(&failed)?.pop() else {
        return Ok(None);
    };
    store.insert_hypothesis(&h)?;
    let lesson = Lesson::candidate(&h, &HeuristicConfidence);
    LessonStore::insert(store, &lesson)?;
    Ok(Some(lesson))
}
