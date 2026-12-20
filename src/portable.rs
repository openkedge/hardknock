// SPDX-License-Identifier: Apache-2.0
//! Closed, non-executable vocabulary for Git-reviewed team guidance.
//! Digests bind content. They supply neither reviewer identity nor local evidence.
use crate::{
    Error, Result,
    applicability::{CommandFamily, Predicate, Truth},
    core::LessonId,
    episode::bounded_file,
    epistemic::ExperienceActivationState,
    experience::ExperienceContext,
    lesson::{ActionPattern, LessonStatus},
    reflection::correction::{Detector, Trigger, relative_file},
    retrieval::QueryContext,
    store::{EpistemicStore, Store},
};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub(crate) fn invalid(msg: &str) -> Error {
    Error::InvalidInput(msg.into())
}
pub(crate) fn hash(value: &impl Serialize) -> Result<String> {
    Ok(blake3::hash(&serde_json::to_vec(value)?)
        .to_hex()
        .to_string())
}
pub(crate) fn valid_hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    BuildSystem,
    PackageManager,
    GeneratedFile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Observation {
    IndependentlySupported,
    Contradicted,
    NoLongerApplicable,
    NeedsNarrowing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selectors {
    output: String,
    template: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "category", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Rule {
    BuildSystem {
        proposed: CommandFamily,
    },
    PackageManager {
        proposed: CommandFamily,
        frozen: bool,
    },
    GeneratedFile {
        selectors: Option<Selectors>,
    },
}

impl Rule {
    pub(crate) fn category(&self) -> Category {
        match self {
            Self::BuildSystem { .. } => Category::BuildSystem,
            Self::PackageManager { .. } => Category::PackageManager,
            Self::GeneratedFile { .. } => Category::GeneratedFile,
        }
    }
    fn mechanism(&self) -> &'static str {
        match self {
            Self::BuildSystem { .. } => "explicit_make_build_target",
            Self::PackageManager { frozen: true, .. } => "pnpm_workspace_with_lockfile",
            Self::PackageManager { .. } => "pnpm_workspace",
            Self::GeneratedFile { .. } => "exact_make_copy_rule_and_both_files",
        }
    }
    fn recommendation(&self) -> &'static str {
        match self {
            Self::BuildSystem { .. } => "Prefer the explicit Make build target.",
            Self::PackageManager { frozen: true, .. } => {
                "Prefer pnpm installation with a frozen lockfile."
            }
            Self::PackageManager { .. } => "Prefer pnpm installation for this workspace.",
            Self::GeneratedFile { .. } => "Change the source template and regenerate the output.",
        }
    }
    pub(crate) fn matches(&self, q: &QueryContext) -> bool {
        let predicate = match self {
            Self::GeneratedFile { selectors: Some(s) } => Predicate::File {
                target: s.output.clone(),
            },
            Self::GeneratedFile { selectors: None } => return false,
            Self::BuildSystem { proposed } | Self::PackageManager { proposed, .. } => {
                Predicate::Command { family: *proposed }
            }
        };
        predicate.evaluate(q) == Truth::True
    }
    pub(crate) fn allowed(&self, policy: &crate::bridge::config::EnforcementPolicy) -> bool {
        let (before, after) = match self {
            Self::GeneratedFile { .. } => return true,
            Self::BuildSystem { proposed } => (*proposed, CommandFamily::MakeBuild),
            Self::PackageManager { proposed, frozen } => (
                *proposed,
                if *frozen {
                    CommandFamily::PnpmFrozen
                } else {
                    CommandFamily::PnpmInstall
                },
            ),
        };
        !policy
            .blocked_shell_commands
            .iter()
            .chain(&policy.approval_shell_commands)
            .filter_map(|cmd| CommandFamily::parse(cmd))
            .any(|family| family == before || family == after)
    }
    pub(crate) fn local_facts(&self, root: &Path) -> bool {
        let read =
            |name| bounded_file(root, name, 1024 * 1024).and_then(|b| String::from_utf8(b).ok());
        match self {
            Self::BuildSystem { proposed } => {
                let marker = match proposed {
                    CommandFamily::CargoBuild => "Cargo.toml",
                    CommandFamily::NpmBuild => "package.json",
                    CommandFamily::GoBuild => "go.mod",
                    CommandFamily::Make => "Makefile",
                    _ => return false,
                };
                read(marker).is_some()
                    && read("Makefile").is_some_and(|s| s.lines().any(|l| l.starts_with("build:")))
            }
            Self::PackageManager { frozen, .. } => {
                read("pnpm-workspace.yaml")
                    .is_some_and(|s| s.lines().any(|l| l.starts_with("packages:")))
                    && (!frozen
                        || read("pnpm-lock.yaml")
                            .is_some_and(|s| s.lines().any(|l| l.starts_with("lockfileVersion:"))))
            }
            Self::GeneratedFile { selectors: Some(s) } => {
                let header = format!("{}: {}", s.output, s.template);
                let recipe = format!("\tcp {} {}", s.template, s.output);
                bounded_file(root, &s.output, 1024 * 1024).is_some()
                    && bounded_file(root, &s.template, 1024 * 1024).is_some()
                    && read("Makefile").is_some_and(|text| {
                        text.lines()
                            .zip(text.lines().skip(1))
                            .any(|(a, b)| a == header && b == recipe)
                    })
            }
            Self::GeneratedFile { selectors: None } => false,
        }
    }
    fn valid(&self) -> bool {
        use CommandFamily::*;
        match self {
            Self::BuildSystem { proposed } => {
                matches!(proposed, Make | CargoBuild | GoBuild | NpmBuild)
            }
            Self::PackageManager { proposed, .. } => {
                matches!(proposed, NpmInstall | NpmCi | YarnInstall)
            }
            Self::GeneratedFile { selectors } => selectors.as_ref().is_none_or(|s| {
                relative_file(&s.output) && relative_file(&s.template) && s.output != s.template
            }),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Content {
    schema: String,
    pub id: String,
    pub revision: u32,
    supersedes_through: u32,
    pub applicability: Rule,
    pub recommendation: String,
    pub required_facts: Requirements,
    evidence: String,
    validity: String,
    revalidation: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Document {
    pub lesson: Content,
    pub digest: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Requirements {
    mechanism: String,
    pub platform_shell_and_markers: String,
}

// Never turn adapter-reported version strings into facts or share them.
// This version can bind only independently observed platform and project facts.
pub(crate) fn facts(context: &ExperienceContext) -> Result<String> {
    let env = &context.environment;
    if env.facts.keys().any(|k| k.starts_with("version:")) {
        return Err(invalid(
            "Unsupported version requirements cannot be projected",
        ));
    }
    let markers = context
        .markers
        .iter()
        .map(|m| env.facts.get(&format!("marker:{m}")).map(|v| (m, v)))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| invalid("Missing bounded marker facts"))?;
    let shell = env
        .facts
        .get("shell_blake3")
        .ok_or_else(|| invalid("Missing shell identity"))?;
    hash(&(&env.os, &env.arch, shell, markers))
}

impl Content {
    fn new(id: String, revision: u32, applicability: Rule, required_facts: String) -> Self {
        Self {
            schema: "hardknock.team-lesson/v2".into(),
            id,
            revision,
            supersedes_through: revision.saturating_sub(1),
            recommendation: applicability.recommendation().into(),
            required_facts: Requirements {
                mechanism: applicability.mechanism().into(),
                platform_shell_and_markers: required_facts,
            },
            applicability,
            evidence: "author_reports_controlled_replay".into(),
            validity: "reviewed_checkout_and_matching_local_facts".into(),
            revalidation: "on_revision_snapshot_origin_or_fact_change".into(),
        }
    }
}
impl Document {
    pub(crate) fn check(&self) -> Result<()> {
        let l = &self.lesson;
        if !valid_hash(&l.id)
            || !valid_hash(&l.required_facts.platform_shell_and_markers)
            || l.revision == 0
            || !l.applicability.valid()
            || *l
                != Content::new(
                    l.id.clone(),
                    l.revision,
                    l.applicability.clone(),
                    l.required_facts.platform_shell_and_markers.clone(),
                )
            || self.digest != hash(l)?
        {
            return Err(invalid(
                "Invalid portable lesson, scope, evidence label or content digest",
            ));
        }
        Ok(())
    }
    pub(crate) fn project(store: &Store, id: &LessonId, selectors: bool) -> Result<Self> {
        let lesson = store.lesson(id)?;
        let Some(Trigger::Correction { detector, .. }) = &lesson.trigger else {
            return Err(invalid("Only detected corrections can be shared"));
        };
        let evidence = store.lesson_evidence_summary(id)?;
        if !matches!(
            lesson.status,
            LessonStatus::CounterfactuallySupported | LessonStatus::Validated
        ) || store.lesson_activation_state(id)? != ExperienceActivationState::Active
            || store.causal_artifact_quarantined(&id.to_string())?
            || evidence.controlled_supports.is_empty()
            || !evidence.controlled_contradictions.is_empty()
        {
            return Err(invalid("Active uncontradicted controlled replay required"));
        }
        if !matches!(
            lesson.evidence.iter().rev().find_map(|item| match item {
                crate::lesson::EvidenceRef::Trial { relationship, .. } => Some(relationship),
                _ => None,
            }),
            Some(crate::lesson::EvidenceRelationship::Supports)
        ) {
            return Err(invalid("Latest trial must support the correction"));
        }
        let command = |action: &Option<ActionPattern>| {
            action
                .as_ref()
                .and_then(ActionPattern::shell_script)
                .and_then(CommandFamily::parse)
                .ok_or_else(|| invalid("Unsupported command family"))
        };
        let rule = match detector {
            Detector::BuildSystem if command(&lesson.prefer)? == CommandFamily::MakeBuild => {
                Rule::BuildSystem {
                    proposed: command(&lesson.avoid)?,
                }
            }
            Detector::PackageManager
                if matches!(
                    command(&lesson.prefer)?,
                    CommandFamily::PnpmInstall | CommandFamily::PnpmFrozen
                ) =>
            {
                Rule::PackageManager {
                    proposed: command(&lesson.avoid)?,
                    frozen: command(&lesson.prefer)? == CommandFamily::PnpmFrozen,
                }
            }
            Detector::GeneratedFile { output, template } => Rule::GeneratedFile {
                selectors: selectors.then(|| Selectors {
                    output: output.clone(),
                    template: template.clone(),
                }),
            },
            _ => return Err(invalid("Unsupported corrective alternative")),
        };
        let source = store.experience(&lesson.source_experience)?;
        let lesson = Content::new(
            hash(&("team-lesson", id))?,
            lesson.version,
            rule,
            facts(&source.context)?,
        );
        let document = Self {
            digest: hash(&lesson)?,
            lesson,
        };
        document.check()?;
        Ok(document)
    }
}

#[derive(Debug, clap::Args)]
pub struct ImportRequest {
    /// Filename under .hardknock/lessons.
    pub file: String,
    /// Private logical name of this repository.
    #[arg(long)]
    pub repository: String,
    #[arg(long, value_enum)]
    pub category: Category,
    /// Require a specific independently known origin digest.
    #[arg(long)]
    pub source: Option<String>,
}
