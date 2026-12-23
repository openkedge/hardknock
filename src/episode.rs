// SPDX-License-Identifier: Apache-2.0
//! Private, bounded projections of Bridge checkpoints. Only the local
//! evaluator ends an attempt. An adapter result is never a check.
use crate::{
    bridge::{
        engine::{RecordedAction, RunRecord, Session},
        protocol::{ActionDecision, NormalizedAction, RunTermination},
        recording::git,
    },
    core::{ExperienceId, LessonId},
    experience::{Experience, Outcome},
    reflection::correction::{
        BuildSystem, CorrectionDetector, Detector, PackageManager, relative_file, task_hash,
    },
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Read, path::Path};

pub(crate) const UNKNOWN_TASK: &str = "External agent task (summary unavailable)";
const MAX_ACTIONS: usize = 32;
pub(crate) const MAX_ATTEMPTS: usize = 8;
type Files = BTreeMap<String, String>;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActionContext {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) observation: Option<crate::bridge::protocol::ToolObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) reconstruction: Option<String>,
    task: String,
    pub(crate) overlapping: bool,
    config_changed: bool,
}

impl ActionContext {
    pub(crate) fn at_proposal(session: &Session, config_changed: bool, concurrent: bool) -> Self {
        Self {
            observation: None,
            reconstruction: None,
            task: task_hash(&session.task),
            overlapping: concurrent
                || session.actions[session.next_action_start..]
                    .iter()
                    .any(|a| a.result.is_none())
                || session.runs.values().any(|r| r.status == "queued"),
            config_changed,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Read,
    Search,
    Edit,
    Create,
    Delete,
    Build,
    Install,
    Test,
    Regenerate,
    PolicyDecision,
    ExternalEffect,
    Unknown,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Observation {
    pub ordinal: usize,
    pub category: Category,
    pub reported_success: Option<bool>,
    pub policy_restricted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    MissingCheck,
    Interrupted,
    IncompleteAction,
    ConcurrentActivity,
    AmbiguousTask,
    ChangedCriteria,
    ChangedEnvironment,
    ChangedRepository,
    DirtyStart,
    IncompleteSnapshot,
    UnrelatedChanges,
    EvaluatorMutation,
    Redacted,
    ExternalEffect,
    PolicyDecision,
    UnknownOperation,
    ConflictingCorrections,
    UnverifiedRelationship,
    MissingFailure,
    AwaitingCorrection,
    TransientFailure,
    BudgetExceeded,
    NoReplayRecipe,
    NoIndependentVerification,
    AmbiguousWriter,
    MissingObservation,
    StaleApproval,
    CheckDisagreement,
    NonReproducible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Classification {
    Observed,
    Candidate,
    ReplaySupported,
    Contradicted,
    Inconclusive,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Attempt {
    pub experience: ExperienceId,
    pub initial_tree: String,
    pub observed_state: Option<String>,
    pub task_digest: String,
    pub checks_digest: String,
    pub environment_digest: String,
    pub actions: Vec<Observation>,
    pub agent_claim: Option<bool>,
    pub evaluation: Outcome,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Episode {
    pub id: String,
    pub session_digest: String,
    pub attempts: Vec<Attempt>,
    pub classification: Classification,
    pub reason: Option<Reason>,
    pub lesson: Option<LessonId>,
    pub replay_available: bool,
    pub provenance: String,
}

// Keep selectors and observed scripts out of the inspectable projection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Change {
    Write {
        path: String,
        script: Option<String>,
    },
    Command(String),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Checkpoint {
    pub attempt: Attempt,
    pub changes: Vec<Change>,
    pub files: Files,
    pub clean_start: bool,
    pub reason: Option<Reason>,
    pub start: usize,
    pub end: usize,
}

fn digest(value: &impl Serialize) -> String {
    blake3::hash(&serde_json::to_vec(value).expect("serializable evidence"))
        .to_hex()
        .to_string()
}

fn redacted(s: &str) -> bool {
    s.contains("[REDACTED]") || s.contains("…[truncated]") || s.contains('\0')
}

// Open each component from its parent. Neither Git nor the adapter may
// redirect a content read through a symlink or a special file.
pub(crate) fn bounded_file(root: &Path, path: &str, max: u64) -> Option<Vec<u8>> {
    if !relative_file(path) {
        return None;
    }
    read_beneath(root, path, max)
}

pub(crate) fn team_document(root: &Path, name: &str) -> Option<Vec<u8>> {
    if !relative_file(name) || name.contains('/') || !name.ends_with(".json") {
        return None;
    }
    read_beneath(root, &format!(".hardknock/lessons/{name}"), 16384)
}

fn read_beneath(root: &Path, path: &str, max: u64) -> Option<Vec<u8>> {
    use rustix::fs::{Mode, OFlags, open, openat};
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
    let mut fd = open(root, flags | OFlags::DIRECTORY, Mode::empty()).ok()?;
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        let kind = if parts.peek().is_some() {
            OFlags::DIRECTORY
        } else {
            OFlags::empty()
        };
        let next = openat(&fd, part, flags | kind, Mode::empty()).ok()?;
        fd = next;
    }
    let file = std::fs::File::from(fd);
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > max {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 == meta.len()).then_some(bytes)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Snapshot {
    pub(crate) files: Files,
    environment: String,
}

impl Snapshot {
    pub(crate) fn capture(session: &Session, actions: &[RecordedAction]) -> Result<Self, Reason> {
        if actions.len() > MAX_ACTIONS {
            return Err(Reason::BudgetExceeded);
        }
        if session.cwd != session.starting_state.repo_path
            || session.starting_state.git_commit == "unversioned"
        {
            return Err(Reason::IncompleteSnapshot);
        }
        let cwd = &session.cwd;
        let commit = git(cwd, &["rev-parse", "HEAD^{commit}"]).ok_or(Reason::IncompleteSnapshot)?;
        if commit != session.starting_state.git_commit {
            return Err(Reason::ChangedRepository);
        }
        let status = git(
            cwd,
            &[
                "status",
                "--porcelain=v1",
                "-z",
                "--no-renames",
                "--untracked-files=all",
            ],
        )
        .ok_or(Reason::IncompleteSnapshot)?;
        let mut files = Files::new();
        for entry in status.split_terminator('\0') {
            if files.len() >= 8 {
                return Err(Reason::BudgetExceeded);
            }
            let path = entry.strip_prefix(" M ").ok_or(Reason::UnrelatedChanges)?;
            let bytes = bounded_file(cwd, path, 1024 * 1024).ok_or(Reason::IncompleteSnapshot)?;
            files.insert(path.into(), blake3::hash(&bytes).to_hex().to_string());
        }
        let mut markers = Vec::new();
        for name in crate::experience::MARKERS {
            if cwd
                .join(name)
                .try_exists()
                .map_err(|_| Reason::IncompleteSnapshot)?
            {
                markers.push(*name);
            }
        }
        if markers != session.context.markers {
            return Err(Reason::ChangedEnvironment);
        }
        let shell =
            crate::store::artifact(Path::new("/bin/sh")).map_err(|_| Reason::IncompleteSnapshot)?;
        if session.context.environment.facts.get("shell_blake3") != Some(&shell.blake3) {
            return Err(Reason::ChangedEnvironment);
        }
        Ok(Self {
            files,
            environment: digest(&(&session.context.environment.fingerprint, markers)),
        })
    }
}

pub(crate) fn file_path(root: &Path, path: &str) -> Option<String> {
    let p = Path::new(path);
    let p = if p.is_absolute() {
        p.strip_prefix(root).ok()?.to_str()?
    } else {
        path
    };
    relative_file(p).then(|| p.into())
}

pub(crate) fn operation(root: &Path, action: &NormalizedAction) -> (Category, Option<Change>) {
    use Category::*;
    let command = match action {
        NormalizedAction::FileRead { path } if file_path(root, path).is_some() => {
            return (Read, None);
        }
        NormalizedAction::FileWrite { path } => {
            let Some(path) = file_path(root, path) else {
                return (Unknown, None);
            };
            return (Edit, Some(Change::Write { path, script: None }));
        }
        NormalizedAction::FileDelete { .. } => return (Delete, None),
        NormalizedAction::Network { .. } => return (ExternalEffect, None),
        NormalizedAction::Shell { command, cwd } if Path::new(cwd) == root => command.as_str(),
        _ => return (Unknown, None),
    };
    let words = command.split(' ').collect::<Vec<_>>();
    match words.as_slice() {
        ["cat", file] if relative_file(file) => (Read, None),
        ["grep", term, file] if relative_file(term) && relative_file(file) => (Search, None),
        ["cp", src, dst] | ["cat" | "echo", src, ">", dst]
            if relative_file(src) && relative_file(dst) =>
        {
            (
                Edit,
                Some(Change::Write {
                    path: (*dst).into(),
                    script: Some(command.into()),
                }),
            )
        }
        ["make"]
        | ["make", "build"]
        | ["cargo", "build"]
        | ["npm", "run", "build"]
        | ["go", "build", "./..."] => (Build, Some(Change::Command(command.into()))),
        ["npm", "ci" | "install"]
        | ["pnpm" | "yarn", "install"]
        | ["pnpm", "install", "--frozen-lockfile"] => {
            (Install, Some(Change::Command(command.into())))
        }
        ["cargo" | "npm" | "make", "test"] => (Test, None),
        _ => (Unknown, None),
    }
}

impl Checkpoint {
    pub(crate) fn observe(
        session: &Session,
        run: &RunRecord,
        exp: &Experience,
        before: Result<Snapshot, Reason>,
        after: Result<Snapshot, Reason>,
    ) -> Self {
        let mut reason = match (run.termination, exp.outcome) {
            (_, Outcome::TimedOut | Outcome::Interrupted)
            | (RunTermination::TimedOut | RunTermination::Interrupted, _) => {
                Some(Reason::Interrupted)
            }
            (_, Outcome::Inconclusive) => Some(Reason::MissingCheck),
            _ if exp.evaluation.validate().is_err()
                || exp.evaluation.checks.iter().any(|c| {
                    c.action
                        .as_ref()
                        .is_none_or(|a| a.exit_code.is_none() || a.signal.is_some())
                }) =>
            {
                Some(Reason::NoIndependentVerification)
            }
            _ => None,
        };
        if let Some(window) = &session.native {
            if let Some(issue) = window.issue {
                reason = Some(issue);
            } else if !window.matches_checks(&exp.evaluation.spec.checks) {
                reason = Some(Reason::StaleApproval);
            } else if before
                .as_ref()
                .is_ok_and(|snap| !window.matches_snapshot(snap))
            {
                reason = Some(Reason::UnrelatedChanges);
            } else if run.run_id.starts_with("native-check-")
                && session.actions[run.action_end - 1]
                    .result
                    .as_ref()
                    .is_none_or(|r| r.success != (exp.outcome == Outcome::Success))
            {
                reason = reason.or(Some(Reason::CheckDisagreement));
            }
        }
        let task = task_hash(&exp.goal);
        if exp.goal.trim().is_empty() || exp.goal == UNKNOWN_TASK {
            reason = Some(Reason::AmbiguousTask)
        }
        if redacted(&exp.goal) || exp.evaluation.spec.checks.iter().any(|c| redacted(c)) {
            reason = Some(Reason::Redacted)
        }
        let mut actions = vec![];
        let mut changes = vec![];
        for (i, a) in session.actions[run.action_start..run.action_end]
            .iter()
            .take(MAX_ACTIONS)
            .enumerate()
        {
            let (mut category, mut change) = operation(&session.cwd, &a.action);
            if session
                .native
                .as_ref()
                .is_some_and(|n| n.trigger(&session.cwd, &a.action))
            {
                category = Category::Test;
                change = None;
            } else if let Some(Change::Write { script, .. }) = &mut change
                && script.is_none()
            {
                *script = a
                    .episode_context
                    .as_ref()
                    .and_then(|m| m.reconstruction.clone());
            }
            let policy_restricted = matches!(
                a.decision,
                ActionDecision::Block { .. } | ActionDecision::RequireApproval { .. }
            );
            let issue = if a.result.is_none() {
                Some(Reason::IncompleteAction)
            } else if redacted(&serde_json::to_string(&a.action).unwrap_or_default()) {
                Some(Reason::Redacted)
            } else if category == Category::ExternalEffect {
                Some(Reason::ExternalEffect)
            } else if category == Category::Unknown {
                Some(Reason::UnknownOperation)
            } else if policy_restricted {
                Some(Reason::PolicyDecision)
            } else if let Some(meta) = &a.episode_context {
                if meta.observation.as_ref().is_some_and(|o| o.ambiguous) {
                    Some(Reason::AmbiguousWriter)
                } else if meta.overlapping {
                    Some(Reason::ConcurrentActivity)
                } else if meta.task != task {
                    Some(Reason::AmbiguousTask)
                } else if meta.config_changed {
                    Some(Reason::ChangedEnvironment)
                } else if category == Category::Delete {
                    Some(Reason::UnknownOperation)
                } else {
                    None
                }
            } else {
                Some(Reason::IncompleteSnapshot)
            };
            reason = reason.or(issue);
            if let Some(change) = change {
                if change.is_copy_from(changes.last()) {
                    category = Category::Regenerate
                }
                changes.push(change);
            }
            actions.push(Observation {
                ordinal: run.action_start + i,
                category,
                policy_restricted,
                reported_success: a.result.as_ref().map(|r| r.success),
            });
        }
        let mut files = Files::new();
        let mut observed_state = None;
        let mut environment_digest = exp.context.environment.fingerprint.clone();
        match (before, after) {
            (Err(e), _) | (_, Err(e)) => reason = reason.or(Some(e)),
            (Ok(a), Ok(b)) if a != b => reason = reason.or(Some(Reason::EvaluatorMutation)),
            (Ok(snapshot), _) => {
                files = snapshot.files;
                observed_state = Some(digest(&(&exp.starting_state, &files)));
                environment_digest = snapshot.environment;
                if files.keys().any(|p| {
                    !changes
                        .iter()
                        .any(|c| matches!(c,Change::Write{path,..} if p==path))
                }) {
                    reason = reason.or(Some(Reason::UnrelatedChanges));
                }
                for change in &changes {
                    if let Change::Write { path, script } = change {
                        let Some(actual) = files.get(path) else {
                            reason = reason.or(Some(Reason::IncompleteSnapshot));
                            continue;
                        };
                        if let Some(script) = script {
                            let expected = if let Some(text) = script
                                .strip_prefix("echo ")
                                .and_then(|s| s.split_once(" > ").map(|(s, _)| s))
                            {
                                Some(format!("{text}\n").into_bytes())
                            } else {
                                script
                                    .split(' ')
                                    .nth(1)
                                    .and_then(|src| bounded_file(&session.cwd, src, 1024 * 1024))
                            };
                            if expected.is_none_or(|b| blake3::hash(&b).to_hex().as_str() != actual)
                            {
                                reason = reason.or(Some(Reason::UnrelatedChanges));
                            }
                        }
                    }
                }
            }
        }
        Self {
            attempt: Attempt {
                experience: exp.id.clone(),
                initial_tree: exp.starting_state.tree_hash.clone(),
                observed_state,
                task_digest: task,
                checks_digest: digest(&exp.evaluation.spec),
                environment_digest,
                actions,
                agent_claim: run.claimed_success,
                evaluation: exp.outcome,
            },
            changes,
            files,
            clean_start: session.clean_start,
            reason,
            start: run.action_start,
            end: run.action_end,
        }
    }
}

impl Change {
    fn is_copy_from(&self, previous: Option<&Change>) -> bool {
        matches!((previous,self),(Some(Self::Write{path:src,..}), Self::Write{path:dst,script:Some(cmd)}) if cmd==&format!("cp {src} {dst}") && src!=dst)
    }
}

pub(crate) struct Correction {
    pub detector: Detector,
    pub scripts: Option<(String, String)>,
}

pub(crate) fn compare(
    failure: &Checkpoint,
    success: &Checkpoint,
    markers: &[String],
) -> Result<Correction, Reason> {
    if failure.attempt.observed_state == success.attempt.observed_state
        && failure.changes == success.changes
    {
        return Err(Reason::TransientFailure);
    }
    match (failure.changes.as_slice(), success.changes.as_slice()) {
        ([Change::Command(a)], [Change::Command(b)]) => {
            let detector = BuildSystem
                .detect(markers, a, b)
                .or_else(|| PackageManager.detect(markers, a, b))
                .ok_or(Reason::ConflictingCorrections)?;
            Ok(Correction {
                detector,
                scripts: Some((a.clone(), b.clone())),
            })
        }
        (
            [
                Change::Write {
                    path: output,
                    script: a,
                },
            ],
            [
                write @ Change::Write {
                    path: template,
                    script: b,
                },
                copy @ Change::Write {
                    path,
                    script: Some(regenerate),
                },
            ],
        ) if path == output
            && copy.is_copy_from(Some(write))
            && success.files.get(output) == success.files.get(template)
            && success.files.get(output) == failure.files.get(output)
            && success.files.contains_key(output) =>
        {
            let scripts = match (a, b) {
                (Some(a), Some(b))
                    if a.rsplit_once(' ').map(|v| v.0) == b.rsplit_once(' ').map(|v| v.0) =>
                {
                    Some((a.clone(), format!("{b} && {regenerate}")))
                }
                (None, None) => None,
                _ => return Err(Reason::ConflictingCorrections),
            };
            Ok(Correction {
                detector: Detector::GeneratedFile {
                    output: output.clone(),
                    template: template.clone(),
                },
                scripts,
            })
        }
        _ => Err(Reason::UnverifiedRelationship),
    }
}
