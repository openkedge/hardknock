// SPDX-License-Identifier: Apache-2.0
//! Structural evidence is reconstructed from local records. Providers only
//! inspect data. They never run the generator or confer replay authority.
use crate::{
    core::{ExperienceId, StateRef},
    experience::Experience,
    reflection::correction::relative_file,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Evidence {
    Evaluator { check: usize },
    ObservedSequence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Qualification {
    Observed,
    ReplaySupported,
    Invalidated,
}

#[derive(Clone, Debug)]
pub struct Relationship {
    pub source: String,
    pub derived: String,
    pub generator: &'static str,
    pub observation: ExperienceId,
    pub evidence: Evidence,
    pub snapshot: StateRef,
    pub qualification: Qualification,
}

impl Relationship {
    /// A different checkout requires a separately reviewed binding. On the
    /// original checkout both endpoints must still match the observed blobs.
    pub(crate) fn qualify(&mut self, replay_supported: bool) {
        let state = &self.snapshot;
        let unchanged = |path: &str| {
            let Some(bytes) = crate::episode::bounded_file(&state.repo_path, path, 1024 * 1024)
            else {
                return false;
            };
            let object = format!("{}:{path}", state.git_commit);
            crate::bridge::recording::git_bytes(
                &state.repo_path,
                &["--no-replace-objects", "cat-file", "blob", &object],
            )
            .is_some_and(|blob| blob == bytes)
        };
        if replay_supported {
            self.qualification = if unchanged(&self.source) && unchanged(&self.derived) {
                Qualification::ReplaySupported
            } else {
                Qualification::Invalidated
            };
        }
    }
}

pub trait RelationshipProvider {
    fn observe(
        &self,
        attempt: &Experience,
        source: &str,
        derived: &str,
        alternative: &str,
    ) -> Option<Relationship>;
}

pub struct DirectCopy;

impl RelationshipProvider for DirectCopy {
    fn observe(
        &self,
        attempt: &Experience,
        source: &str,
        derived: &str,
        alternative: &str,
    ) -> Option<Relationship> {
        if source == derived || !relative_file(source) || !relative_file(derived) {
            return None;
        }
        let copy = format!("cp {source} {derived}");
        let evidence = if alternative
            .split_once(" && ")
            .is_some_and(|(_, step)| step == copy)
        {
            Evidence::ObservedSequence
        } else {
            let check = attempt.evaluation.spec.checks.iter().position(|check| {
                check == &copy
                    || check
                        .split_once(" && ")
                        .is_some_and(|(first, _)| first == copy)
            })?;
            Evidence::Evaluator { check }
        };
        Some(Relationship {
            source: source.into(),
            derived: derived.into(),
            generator: "cp",
            observation: attempt.id.clone(),
            evidence,
            snapshot: attempt.starting_state.clone(),
            qualification: Qualification::Observed,
        })
    }
}
