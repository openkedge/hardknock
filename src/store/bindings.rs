// SPDX-License-Identifier: Apache-2.0
//! Private, revision-specific trust decisions. Local Git metadata can
//! invalidate a decision, but cannot create one.
use super::Store;
use crate::{
    Error, Result,
    applicability::{Binding, LocalEvidence},
    bridge::recording::git,
    core::{LessonId, StateRef},
    episode::bounded_file,
    lesson::LessonStatus,
    reflection::correction::{Detector, Trigger, relative_file},
};
use rusqlite::params;
use std::{collections::BTreeMap, path::Path};

fn invalid(reason: &str) -> Error {
    Error::InvalidInput(reason.into())
}

pub(super) fn origin(root: &Path) -> Option<String> {
    let remotes = git(root, &["remote"])?;
    if !remotes.lines().any(|name| name == "origin") {
        return Some("absent".into());
    }
    let url = git(
        root,
        &["config", "--local", "--get-all", "remote.origin.url"],
    )?;
    Some(blake3::hash(url.as_bytes()).to_hex().to_string())
}

fn artifact(root: &Path, path: &str) -> Option<String> {
    let bytes = bounded_file(root, path, 1024 * 1024)?;
    Some(blake3::hash(&bytes).to_hex().to_string())
}

#[derive(Debug, clap::Args)]
pub struct BindingRequest {
    pub id: LessonId,
    /// Private logical repository name. No remote lookup.
    #[arg(long)]
    pub repository: String,
    #[arg(long, requires = "template")]
    pub target: Option<String>,
    #[arg(long, requires = "target")]
    pub template: Option<String>,
    #[arg(long)]
    pub component: Option<String>,
    /// Require an exact version fact, e.g. pnpm=10.0.0.
    #[arg(long)]
    pub tool: Option<String>,
}

impl Store {
    pub fn bind_lesson(&self, state: &StateRef, request: &BindingRequest) -> Result<Binding> {
        let BindingRequest {
            id,
            repository,
            target,
            template,
            component,
            tool,
        } = request;
        let root = &state.repo_path;
        let label = |s: &str| relative_file(s) && !s.contains('/') && s.len() <= 64;
        if !label(repository) {
            return Err(invalid("Invalid logical repository name"));
        }
        let required_tool = tool
            .as_ref()
            .map(|s| {
                s.split_once('=')
                    .filter(|(k, v)| label(k) && label(v))
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .ok_or_else(|| invalid("Expected tool=version"))
            })
            .transpose()?;
        let lesson = self.lesson(id)?;
        let Some(Trigger::Correction { detector, .. }) = &lesson.trigger else {
            return Err(invalid("Only corrections can be bound"));
        };
        let summary = self.lesson_evidence_summary(id)?;
        if !matches!(
            lesson.status,
            LessonStatus::CounterfactuallySupported | LessonStatus::Validated
        ) || summary.controlled_supports.is_empty()
            || !summary.controlled_contradictions.is_empty()
        {
            return Err(invalid(
                "Binding requires uncontradicted controlled replay support",
            ));
        }
        let source = self.experience(&lesson.source_experience)?.starting_state;
        if git(
            root,
            &[
                "--no-replace-objects",
                "merge-base",
                "--is-ancestor",
                &source.git_commit,
                &state.git_commit,
            ],
        )
        .is_none()
        {
            return Err(invalid("Destination does not contain the source snapshot"));
        }
        let mut paths: Vec<_> = lesson
            .context_match
            .required_markers
            .iter()
            .map(|m| (m, m))
            .collect();
        let (target, template) = match detector {
            Detector::GeneratedFile {
                output,
                template: src,
            } => {
                let dest = target.as_ref().unwrap_or(output);
                let input = template.as_ref().unwrap_or(src);
                if dest == input
                    || component.as_ref().is_some_and(|c| {
                        !relative_file(c)
                            || ![dest, input]
                                .iter()
                                .all(|p| Path::new(p).starts_with(c) && *p != c)
                    })
                {
                    return Err(invalid(
                        "Mapping must have distinct files inside its component",
                    ));
                }
                paths.extend([(output, dest), (src, input)]);
                (Some(dest.clone()), Some(input.clone()))
            }
            _ if target.is_some() || template.is_some() || component.is_some() => {
                return Err(invalid("Only generated corrections accept file mappings"));
            }
            _ => (None, None),
        };
        let mut facts = BTreeMap::new();
        for (original, path) in paths {
            if !relative_file(original) || !relative_file(path) {
                return Err(invalid("Expected simple relative file paths"));
            }
            let blob = |commit: &str, p: &str| {
                git(
                    root,
                    &[
                        "--no-replace-objects",
                        "rev-parse",
                        "--verify",
                        &format!("{commit}:{p}"),
                    ],
                )
            };
            let prior = blob(&source.git_commit, original);
            if prior.is_none() || prior != blob(&state.git_commit, path) {
                return Err(invalid(
                    "Mapped file must preserve the reviewed source blob",
                ));
            }
            facts.insert(
                path.clone(),
                artifact(root, path).ok_or_else(|| invalid("Cannot verify local file"))?,
            );
        }
        let binding = Binding {
            lesson: id.clone(),
            revision: lesson.version,
            repository: repository.clone(),
            root: root.clone(),
            commit: state.git_commit.clone(),
            origin_digest: origin(root)
                .ok_or_else(|| invalid("Cannot establish local origin state"))?,
            component: component.clone(),
            target,
            template,
            facts,
            required_tool,
            current: true,
        };
        let tx = self.connection.unchecked_transaction()?;
        let conflict:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM lesson_bindings WHERE (root=?1 OR lesson_id=?2) AND json_extract(data,'$.repository')!=?3)",params![root.to_string_lossy(),id.to_string(),repository],|r|r.get(0))?;
        if conflict {
            return Err(invalid("Unbind the conflicting logical repository first"));
        }
        tx.execute("INSERT INTO lesson_bindings(lesson_id,root,data) VALUES(?1,?2,?3) ON CONFLICT(lesson_id,root) DO UPDATE SET data=excluded.data",
            params![id.to_string(),root.to_string_lossy(),serde_json::to_string(&binding)?])?;
        tx.commit()?;
        Ok(binding)
    }

    pub fn unbind_lesson(&self, id: &LessonId, root: &Path) -> Result<bool> {
        Ok(self.connection.execute(
            "DELETE FROM lesson_bindings WHERE lesson_id=?1 AND root=?2",
            params![id.to_string(), root.to_string_lossy()],
        )? == 1)
    }

    pub(crate) fn local_evidence(
        &self,
        lessons: &[crate::lesson::Lesson],
        root: Option<&Path>,
    ) -> Result<LocalEvidence> {
        let mut generated = std::collections::HashSet::new();
        for lesson in lessons {
            let Some(Trigger::Correction {
                detector: Detector::GeneratedFile { output, template },
                ..
            }) = &lesson.trigger
            else {
                continue;
            };
            // A filename heuristic may nominate a candidate. Require an
            // observed copy in the reconstructed sequence or an explicit
            // generator step in the independently configured verifier.
            let copy = format!("cp {template} {output}");
            let observed = lesson
                .prefer
                .as_ref()
                .and_then(|a| a.shell_script())
                .and_then(|s| s.split_once(" && "))
                .is_some_and(|(_, step)| step == copy);
            if observed
                || self
                    .experience(&lesson.source_experience)?
                    .evaluation
                    .spec
                    .checks
                    .iter()
                    .any(|check| {
                        check == &copy
                            || check
                                .split_once(" && ")
                                .is_some_and(|(first, _)| first == copy)
                    })
            {
                generated.insert((
                    lesson.source_experience.clone(),
                    output.clone(),
                    template.clone(),
                ));
            }
        }
        let mut bindings: Vec<Binding> = self.list("SELECT data FROM lesson_bindings")?;
        bindings.retain(|b| root.is_none_or(|p| p == b.root));
        let mut origins = BTreeMap::new();
        for b in &mut bindings {
            let current = origins.entry(&b.root).or_insert_with(|| origin(&b.root));
            b.current = current.as_ref() == Some(&b.origin_digest)
                && b.facts
                    .iter()
                    .all(|(path, digest)| artifact(&b.root, path).as_ref() == Some(digest));
        }
        Ok(LocalEvidence {
            bindings,
            generated,
        })
    }
}
