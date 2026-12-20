// SPDX-License-Identifier: Apache-2.0
//! Required evidence is evaluated before ranking. No shell interpretation, I/O
//! or model calls take place in the hot matching path.
use crate::{
    Error, Result,
    core::{ExperienceId, LessonId},
    development::{DevelopmentConfig, EvidenceState, FreshnessBasis, assess_freshness},
    lesson::{ActionPattern, Lesson},
    reflection::correction::{Detector, Trigger, relative_file, task_hash},
    retrieval::{QueryContext, RejectedLesson, RetrievedLesson},
};
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashSet},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Truth {
    True,
    False,
    Unknown,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Predicate {
    All { required: Vec<Predicate> },
    Root { path: PathBuf },
    Snapshot { commit: String },
    Marker { name: String },
    Fact { name: String, value: String },
    Platform { os: String, arch: String },
    File { target: String },
    Component { root: String },
    Command { family: CommandFamily },
}

impl Predicate {
    pub fn evaluate(&self, q: &QueryContext) -> Truth {
        use Truth::*;
        let result = match self {
            Self::All { required } => {
                let mut outcome = if required.is_empty() { Unknown } else { True };
                for p in required {
                    match p.evaluate(q) {
                        False => return False,
                        Unknown => outcome = Unknown,
                        True => {}
                    }
                }
                return outcome;
            }
            Self::Root { path } => q.repository.path == *path && q.environment.cwd == *path,
            Self::Snapshot { commit } => {
                if q.repository.commit.is_empty() || q.repository.commit == "unversioned" {
                    return Unknown;
                }
                q.repository.commit == *commit
            }
            Self::Marker { name } => q.detected_markers.contains(name),
            Self::Fact { name, value } => match q.environment.facts.get(name) {
                None => return Unknown,
                Some(actual) => actual == value,
            },
            Self::Platform { os, arch } => q.environment.os == *os && q.environment.arch == *arch,
            Self::File { target } => match explicit_file(q) {
                Some(p) => p == target,
                None => return Unknown,
            },
            Self::Component { root } => match explicit_file(q) {
                Some(p) => Path::new(p).starts_with(root),
                None => return Unknown,
            },
            Self::Command { family } => match q.proposed_actions.as_slice() {
                [ActionPattern::ShellCommand { pattern }] => {
                    CommandFamily::parse(pattern).as_ref() == Some(family)
                }
                _ => return Unknown,
            },
        };
        if result { True } else { False }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandFamily {
    Make,
    MakeBuild,
    CargoBuild,
    NpmBuild,
    GoBuild,
    NpmInstall,
    NpmCi,
    YarnInstall,
    PnpmInstall,
    PnpmFrozen,
}
impl CommandFamily {
    pub fn parse(command: &str) -> Option<Self> {
        if command.len() > 128 || command.contains(['\n', '\r']) {
            return None;
        }
        Some(
            match command
                .split([' ', '\t'])
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .as_slice()
            {
                ["make"] => Self::Make,
                ["make", "build"] => Self::MakeBuild,
                ["cargo", "build"] => Self::CargoBuild,
                ["npm", "run", "build"] => Self::NpmBuild,
                ["go", "build", "./..."] => Self::GoBuild,
                ["npm", "install"] => Self::NpmInstall,
                ["npm", "ci"] => Self::NpmCi,
                ["yarn", "install"] => Self::YarnInstall,
                ["pnpm", "install"] => Self::PnpmInstall,
                ["pnpm", "install", "--frozen-lockfile"] => Self::PnpmFrozen,
                _ => return None,
            },
        )
    }
    pub(crate) fn canonical(self) -> &'static str {
        match self {
            Self::Make => "make",
            Self::MakeBuild => "make build",
            Self::CargoBuild => "cargo build",
            Self::NpmBuild => "npm run build",
            Self::GoBuild => "go build ./...",
            Self::NpmInstall => "npm install",
            Self::NpmCi => "npm ci",
            Self::YarnInstall => "yarn install",
            Self::PnpmInstall => "pnpm install",
            Self::PnpmFrozen => "pnpm install --frozen-lockfile",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
pub enum ActionHint {
    Edit {
        target: String,
        #[serde(default)]
        component: Option<String>,
    },
    Command {
        family: CommandFamily,
        #[serde(default)]
        tool: Option<String>,
    },
}
impl ActionHint {
    pub fn pattern(&self) -> Result<ActionPattern> {
        match self {
            Self::Edit { target, component }
                if relative_file(target)
                    && component.as_ref().is_none_or(|c| {
                        relative_file(c) && Path::new(target).starts_with(c) && target != c
                    }) =>
            {
                Ok(ActionPattern::FileOperation {
                    pattern: target.clone(),
                })
            }
            Self::Command { family, tool }
                if tool
                    .as_deref()
                    .is_none_or(|t| family.canonical().split(' ').next() == Some(t)) =>
            {
                Ok(ActionPattern::shell(family.canonical()))
            }
            _ => Err(Error::InvalidInput(
                "Invalid structured action context".into(),
            )),
        }
    }
}

fn explicit_file(query: &QueryContext) -> Option<&str> {
    let [ActionPattern::FileOperation { pattern }] = query.proposed_actions.as_slice() else {
        return None;
    };
    let p = Path::new(pattern);
    let relative = if p.is_absolute() {
        p.strip_prefix(&query.repository.path).ok()?.to_str()?
    } else {
        pattern
    };
    relative_file(relative).then_some(relative)
}

pub(crate) fn signal(lesson: &Lesson, q: &QueryContext) -> Option<&'static str> {
    let Some(Trigger::Correction {
        detector,
        task_hash: expected,
        ..
    }) = &lesson.trigger
    else {
        return None;
    };
    if !q.proposed_actions.is_empty() {
        if let Detector::GeneratedFile { output, .. } = detector {
            if (Predicate::File {
                target: output.clone(),
            })
            .evaluate(q)
                == Truth::True
            {
                return Some("generated_target");
            }
            return matches!(q.proposed_actions.as_slice(),[a] if Some(a)==lesson.avoid.as_ref())
                .then_some("proposed_action");
        }
        let family = CommandFamily::parse(lesson.avoid.as_ref()?.shell_script()?)?;
        return ((Predicate::Command { family }).evaluate(q) == Truth::True)
            .then_some("command_family");
    }
    if let Detector::GeneratedFile { output, .. } = detector {
        let mut paths = q
            .task
            .split(|c: char| c.is_whitespace() || ",:;!?()[]'\"`".contains(c))
            .map(|s| s.trim_end_matches('.'))
            .filter(|s| s.contains('/') || s.contains('.'));
        return (paths.next() == Some(output.as_str()) && paths.next().is_none())
            .then_some("generated_target");
    }
    (task_hash(&q.task) == *expected).then_some("same_task")
}

/// A private decision about exactly one lesson revision and destination.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Binding {
    pub lesson: LessonId,
    pub revision: u32,
    pub repository: String,
    pub root: PathBuf,
    pub commit: String,
    pub origin_digest: String,
    pub component: Option<String>,
    pub target: Option<String>,
    pub template: Option<String>,
    pub facts: BTreeMap<String, String>,
    pub required_tool: Option<(String, String)>,
    #[serde(skip)]
    pub(crate) current: bool,
}

/// Evidence resolved during cache refresh, never from an action hint.
#[derive(Clone, Default)]
pub struct LocalEvidence {
    pub(crate) bindings: Vec<Binding>,
    pub(crate) generated: HashSet<(ExperienceId, String, String)>,
}

pub(crate) fn project<'a>(
    lesson: &'a Lesson,
    query: &QueryContext,
    basis: Option<&FreshnessBasis>,
    cfg: &DevelopmentConfig,
    local: &LocalEvidence,
) -> std::result::Result<Cow<'a, Lesson>, &'static str> {
    if !matches!(lesson.trigger, Some(Trigger::Correction { .. })) {
        return Ok(Cow::Borrowed(lesson));
    }
    let Some(basis) = basis else {
        return Err("Unknown evidence provenance");
    };
    let source = basis.origin_context.as_ref().unwrap_or(&basis.context);
    let mut candidate = Cow::Borrowed(lesson);
    let last_trial = lesson.evidence.iter().rev().find_map(|e| match e {
        crate::lesson::EvidenceRef::Trial { relationship, .. } => Some(relationship),
        _ => None,
    });
    if lesson.status != crate::lesson::LessonStatus::Candidate
        && !matches!(
            last_trial,
            Some(crate::lesson::EvidenceRelationship::Supports)
        )
    {
        return Err("Missing current controlled trial support");
    }
    let binding = local
        .bindings
        .iter()
        .find(|b| b.lesson == lesson.id && b.root == query.repository.path);
    let mut required = vec![Predicate::Platform {
        os: source.environment.os.clone(),
        arch: source.environment.arch.clone(),
    }];
    for (name, value) in &source.environment.facts {
        if name.starts_with("marker:") || name.starts_with("version:") || name == "shell_blake3" {
            required.push(Predicate::Fact {
                name: name.clone(),
                value: value.clone(),
            });
        }
    }
    required.extend(
        lesson
            .context_match
            .required_markers
            .iter()
            .map(|name| Predicate::Marker { name: name.clone() }),
    );
    if let Some(binding) = binding {
        if !binding.current {
            return Err("Bound remote or repository artifacts changed or unavailable");
        }
        if binding.revision != lesson.version {
            return Err("Binding revision is stale");
        }
        required.push(Predicate::Root {
            path: binding.root.clone(),
        });
        required.push(Predicate::Snapshot {
            commit: binding.commit.clone(),
        });
        if let Some(component) = &binding.component {
            required.push(Predicate::Component {
                root: component.clone(),
            })
        }
        if let Some((tool, version)) = &binding.required_tool {
            required.push(Predicate::Fact {
                name: format!("version:{tool}"),
                value: version.clone(),
            })
        }
        let scoped = candidate.to_mut();
        scoped.context_match.repository = Some(binding.root.clone());
        if let Some(Trigger::Correction {
            detector: Detector::GeneratedFile { output, template },
            ..
        }) = &mut scoped.trigger
        {
            *output = binding.target.clone().ok_or("Missing output binding")?;
            *template = binding.template.clone().ok_or("Missing source binding")?;
            scoped.avoid = Some(ActionPattern::FileOperation {
                pattern: output.clone(),
            });
            scoped.prefer = Some(ActionPattern::FileOperation {
                pattern: template.clone(),
            });
            scoped.rationale = format!(
                "Locally reviewed mapping from {output} to {template}. Review the source before regenerating."
            );
        }
    } else {
        if let Some(Trigger::Correction {
            detector: Detector::GeneratedFile { output, template },
            ..
        }) = &lesson.trigger
            && lesson.status != crate::lesson::LessonStatus::Candidate
            && !local.generated.contains(&(
                lesson.source_experience.clone(),
                output.clone(),
                template.clone(),
            ))
        {
            return Err("Missing verified generator relationship or reviewed binding");
        }
        required.push(Predicate::Root {
            path: source.repository.path.clone(),
        });
        required.push(Predicate::Snapshot {
            commit: source.repository.commit.clone(),
        });
    }
    match (Predicate::All { required }).evaluate(query) {
        Truth::Unknown => return Err("Required local evidence is unknown"),
        Truth::False => {
            return Err("Required repository, component, snapshot or environment does not match");
        }
        Truth::True => {}
    }
    if !candidate.context_match.matches(&query.experience_context()) {
        return Err("Required scope does not match");
    }
    if !matches!(
        assess_freshness(basis, query, None, chrono::Utc::now(), cfg).state,
        EvidenceState::Fresh | EvidenceState::Aging
    ) {
        return Err("Stale or contradicted lesson evidence");
    }
    if signal(&candidate, query).is_none() {
        return Err("Correction target, operation or task does not match");
    }
    Ok(candidate)
}

/// Resolve conflicts before truncation. Never allow a budget to pick one
/// of two contradictory recommendations by accident.
pub(crate) fn select(
    matches: &mut Vec<RetrievedLesson>,
    config: &DevelopmentConfig,
    bytes: usize,
) -> Vec<RejectedLesson> {
    matches.sort_by(|a, b| {
        b.relevance
            .partial_cmp(&a.relevance)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.lesson.evidence.len().cmp(&a.lesson.evidence.len()))
            .then_with(|| {
                b.lesson
                    .context_match
                    .required_markers
                    .len()
                    .cmp(&a.lesson.context_match.required_markers.len())
            })
            .then_with(|| a.lesson.id.to_string().cmp(&b.lesson.id.to_string()))
    });
    let mut choices = BTreeMap::<String, BTreeSet<String>>::new();
    let key = |l: &Lesson| match &l.trigger {
        Some(Trigger::Correction { detector, .. }) => Some(match detector {
            Detector::GeneratedFile { output, .. } => format!("file/{output}"),
            Detector::PackageManager => "install".into(),
            Detector::BuildSystem => "build".into(),
        }),
        _ => None,
    };
    for m in matches.iter() {
        if let Some(k) = key(&m.lesson) {
            let value = serde_json::to_string(&m.lesson.prefer).expect("typed action");
            choices.entry(k).or_default().insert(value);
        }
    }
    let max = config.max_lessons;
    let conflicts = choices.values().filter(|c| c.len() > 1).count();
    let mut seen = BTreeMap::<String, usize>::new();
    let mut remaining = bytes;
    let mut rejected = Vec::new();
    let mut count = 0;
    matches.retain(|m| {
        let cost = if count >= max {
            usize::MAX
        } else {
            serde_json::to_vec(m).map_or(usize::MAX, |b| b.len())
        };
        let reason = match key(&m.lesson) {
            Some(k) if choices[&k].len() > 1 => "Conflicting corrections",
            Some(_) if conflicts > config.max_conflicting_groups => "Conflict budget exhausted",
            Some(k) if seen.get(&k).copied().unwrap_or(0) > config.max_redundant_lessons => {
                "Duplicate correction"
            }
            _ if count >= max || cost > remaining => "Retrieval budget exhausted",
            _ => {
                if let Some(k) = key(&m.lesson) {
                    *seen.entry(k).or_default() += 1;
                }
                count += 1;
                remaining -= cost;
                return true;
            }
        };
        rejected.push(RejectedLesson {
            lesson_id: m.lesson.id.clone(),
            reason: reason.into(),
        });
        false
    });
    rejected
}
