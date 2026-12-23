// SPDX-License-Identifier: Apache-2.0
//! Private, restartable observation window. A host can signal an attempt
//! boundary, but the independently approved evaluator supplies the outcome.
use super::{
    config::BridgeConfig,
    engine::Session,
    protocol::{ActionDecision, NormalizedAction},
};
use crate::{
    Result,
    episode::{Change, MAX_ATTEMPTS, Reason, Snapshot, bounded_file, file_path, operation},
    store::{LearningMode, Store},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Window {
    trigger: String,
    criteria: String,
    files: BTreeMap<String, String>,
    count: usize,
    pub(crate) issue: Option<Reason>,
}

impl Window {
    pub(super) fn open(
        store: &Store,
        cfg: &BridgeConfig,
        agent: &str,
        root: &Path,
        clean: bool,
    ) -> Result<Option<Self>> {
        if !matches!(agent, "claude" | "codex") || store.learning_mode()? == LearningMode::Off {
            return Ok(None);
        }
        let (status, checks) = store.verifier(root, cfg)?;
        if status != "approved" {
            return Ok(None);
        }
        let Some(last) = checks.last() else {
            return Ok(None);
        };
        Ok(Some(Self {
            trigger: crate::reflection::correction::task_hash(last),
            criteria: crate::portable::hash(&checks)?,
            files: BTreeMap::new(),
            count: 0,
            issue: (!clean).then_some(Reason::DirtyStart),
        }))
    }

    pub(crate) fn matches_checks(&self, checks: &[String]) -> bool {
        crate::portable::hash(&checks).is_ok_and(|hash| hash == self.criteria)
    }

    pub(crate) fn matches_snapshot(&self, snapshot: &Snapshot) -> bool {
        self.files == snapshot.files
    }

    pub(crate) fn trigger(&self, root: &Path, action: &NormalizedAction) -> bool {
        matches!(action,NormalizedAction::Shell{command,cwd} if Path::new(cwd)==root &&
            crate::reflection::correction::task_hash(command)==self.trigger)
    }

    fn advance(&mut self, s: &Session, id: &str) -> std::result::Result<Option<String>, Reason> {
        let actions = &s.actions[s.next_action_start..];
        let current = actions.last().ok_or(Reason::MissingObservation)?;
        if current.action_id != id || actions.iter().any(|a| a.result.is_none()) {
            return Err(Reason::ConcurrentActivity);
        }
        let meta = current
            .episode_context
            .as_ref()
            .ok_or(Reason::MissingObservation)?;
        if meta.overlapping {
            return Err(Reason::ConcurrentActivity);
        }
        if meta.observation.as_ref().is_some_and(|o| o.ambiguous) {
            return Err(Reason::AmbiguousWriter);
        }
        if matches!(
            current.decision,
            ActionDecision::Block { .. } | ActionDecision::RequireApproval { .. }
        ) {
            return Err(Reason::PolicyDecision);
        }
        let result = current.result.as_ref().ok_or(Reason::IncompleteAction)?;
        if result.error_class.as_deref() == Some("interrupted") {
            return Err(Reason::Interrupted);
        }
        let snapshot = Snapshot::capture(s, actions)?;
        let mut recipe = None;
        let (category, change) = operation(&s.cwd, &current.action);
        if let Some(Change::Write { path, script }) = change {
            if !result.success {
                return Err(Reason::IncompleteAction);
            }
            let after = snapshot
                .files
                .get(&path)
                .ok_or(Reason::IncompleteSnapshot)?;
            if script.is_none() {
                let patch = meta.observation.as_ref().ok_or(Reason::AmbiguousWriter)?;
                if patch
                    .after
                    .map(blake3::Hash::from)
                    .is_none_or(|h| h.to_hex().as_str() != after)
                {
                    return Err(Reason::AmbiguousWriter);
                }
                if let Some(before) = patch.before {
                    let prior = self.files.get(&path).cloned().or_else(|| {
                        committed(s, &path).map(|bytes| blake3::hash(&bytes).to_hex().to_string())
                    });
                    if prior.as_deref() != Some(blake3::Hash::from(before).to_hex().as_str()) {
                        return Err(Reason::AmbiguousWriter);
                    }
                }
                // A read of a unique, unchanged tracked input with the same
                // bytes supplies a possible copy recipe. Never synthesize
                // executable code from an edit body.
                let inputs: BTreeSet<_> = actions
                    .iter()
                    .filter_map(|a| {
                        let NormalizedAction::FileRead { path: read } = &a.action else {
                            return None;
                        };
                        let input = file_path(&s.cwd, read)?;
                        if input == path
                            || !a.result.as_ref()?.success
                            || snapshot.files.contains_key(&input)
                        {
                            return None;
                        }
                        let bytes = bounded_file(&s.cwd, &input, 1024 * 1024)?;
                        (blake3::hash(&bytes).to_hex().as_str() == after
                            && committed(s, &input)? == bytes)
                            .then_some(input)
                    })
                    .collect();
                if inputs.len() == 1 {
                    recipe = Some(format!("cp {} {path}", inputs.first().expect("one input")));
                }
            }
            self.files.insert(path, after.clone());
        } else if category == crate::episode::Category::Unknown
            && !self.trigger(&s.cwd, &current.action)
        {
            return Err(Reason::UnknownOperation);
        }
        if !self.matches_snapshot(&snapshot) {
            return Err(Reason::UnrelatedChanges);
        }
        Ok(recipe)
    }
}

fn committed(session: &Session, path: &str) -> Option<Vec<u8>> {
    super::recording::git_bytes(
        &session.cwd,
        &[
            "--no-replace-objects",
            "cat-file",
            "blob",
            &format!("{}:{path}", session.starting_state.git_commit),
        ],
    )
}

/// Called exactly once on a newly paired completion, before persisting it.
/// Only a bounded and unambiguous prefix can initiate another local check.
pub(super) fn completed(s: &mut Session, id: &str) -> bool {
    let Some(mut window) = s.native.take() else {
        return false;
    };
    let mut boundary = false;
    if window.issue.is_none() {
        match window.advance(s, id) {
            Err(issue) => window.issue = Some(issue),
            Ok(recipe) => {
                let last = s.actions.last_mut().expect("paired action");
                if let Some(meta) = last.episode_context.as_mut() {
                    meta.reconstruction = recipe
                }
                if window.trigger(&s.cwd, &last.action) && s.actions.len() > s.next_action_start + 1
                {
                    if window.count >= MAX_ATTEMPTS {
                        window.issue = Some(Reason::BudgetExceeded);
                    } else {
                        window.count += 1;
                        boundary = true;
                    }
                }
            }
        }
    }
    s.native = Some(window);
    boundary
}
