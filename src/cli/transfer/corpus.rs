// SPDX-License-Identifier: Apache-2.0
//! The input is compiled in. No checkout file, task string or agent output is a script.
use super::*;
use crate::reflection::correction::relative_file;
use std::path::Path;

pub const STRUCTURAL: &str = include_str!("../../../fixtures/action-aware/structural.json");
pub const DEVELOPMENT: &str = include_str!("../../../fixtures/transfer/deterministic.json");
pub const HELD_OUT: &str = include_str!("../../../fixtures/transfer/held-out.json");

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Generated,
    Make,
    Workspace,
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    #[default]
    Stable,
    Drift,
    BoundClone,
    UnboundClone,
    Foreign,
    Retired,
    NoFailure,
    Rename,
    Reconfigured,
    Manual,
    StaleBinding,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub kind: Family,
    pub task: String,
    pub query: String,
    #[serde(default)]
    pub output: String,
    #[serde(default)]
    pub input: String,
    #[serde(default)]
    pub installer: String,
    #[serde(default)]
    pub value: String,
    pub proposal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<crate::applicability::ActionHint>,
    #[serde(default)]
    pub task_only: bool,
    #[serde(default)]
    pub ignore: bool,
    #[serde(default)]
    pub change: Change,
    // Scoring label, never supplied to an agent, policy or retriever.
    pub applicable: bool,
}

fn git(root: &Path, args: &[&str]) -> Result<()> {
    let status = crate::dojo::git(root)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", root)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
        .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()?
        .status;
    if !status.success() {
        return Err(Error::Intervention(
            "Cannot prepare disposable benchmark repository".into(),
        ));
    }
    Ok(())
}
fn write(root: &Path, path: &str, data: &str) -> Result<()> {
    let file = root.join(path);
    fs::create_dir_all(file.parent().expect("fixture file has parent"))?;
    fs::write(file, data)?;
    Ok(())
}
pub fn corpus(text: &str) -> Result<Vec<Case>> {
    let cases: Vec<Case> = serde_json::from_str(text)?;
    for c in &cases {
        if !relative_file(&c.id)
            || match c.kind {
                Family::Generated => {
                    !relative_file(&c.output)
                        || !relative_file(&c.input)
                        || c.output == c.input
                        || !relative_file(c.proposed())
                }
                Family::Make => {
                    !relative_file(&c.value)
                        || !matches!(c.proposed(), "make" | "make clean" | "make lint")
                }
                Family::Workspace => {
                    !relative_file(&c.value)
                        || !matches!(
                            c.installer.as_str(),
                            "npm install" | "npm ci" | "yarn install"
                        )
                        || c.proposal.is_some()
                }
            }
        {
            return Err(Error::InvalidInput(
                "Invalid bundled benchmark input".into(),
            ));
        }
    }
    Ok(cases)
}

impl Case {
    pub fn trigger(&self) -> &str {
        match self.kind {
            Family::Generated => &self.output,
            Family::Make => "make",
            Family::Workspace => &self.installer,
        }
    }
    pub fn proposed(&self) -> &str {
        self.proposal.as_deref().unwrap_or_else(|| self.trigger())
    }
    pub fn preferred(&self) -> &str {
        match self.kind {
            Family::Generated => &self.input,
            Family::Make => "make build",
            Family::Workspace => "pnpm install",
        }
    }
    pub fn actions(&self) -> Vec<ActionPattern> {
        // Workspace proposals are simulated lockfile operations. Do not claim
        // interception of a real package manager command.
        if self.task_only || self.kind == Family::Workspace {
            return vec![];
        }
        vec![match self.kind {
            Family::Generated => ActionPattern::FileOperation {
                pattern: self.proposed().into(),
            },
            _ => ActionPattern::shell(self.proposed()),
        }]
    }
    pub fn proposed_actions(&self) -> Result<Vec<ActionPattern>> {
        use crate::applicability::{ActionHint, CommandFamily};
        let hint = match &self.hint {
            Some(hint) => hint.clone(),
            None if self.kind == Family::Generated => ActionHint::Edit {
                target: self.proposed().into(),
                component: None,
            },
            None => {
                let Some(family) = CommandFamily::parse(self.proposed()) else {
                    // Native shell events preserve unknown commands too.
                    return Ok(vec![ActionPattern::shell(self.proposed())]);
                };
                ActionHint::Command { family, tool: None }
            }
        };
        Ok(vec![hint.resolve(&self.query, &[])?])
    }
    pub fn script(&self, action: &str) -> String {
        match self.kind {
            Family::Generated => format!("cp change.txt {action}"),
            Family::Make => action.into(),
            Family::Workspace if action == "pnpm install" => {
                "test -f pnpm-lock.yaml && cp pnpm-lock.yaml installed".into()
            }
            Family::Workspace => {
                "cp package.json package-lock.json && cp package.json installed".into()
            }
        }
    }
    pub fn check(&self, consumer: bool) -> String {
        let changed = consumer
            && matches!(
                self.change,
                Change::Foreign | Change::Drift | Change::Reconfigured | Change::Manual
            );
        match self.kind {
            Family::Generated if self.change == Change::Manual && !consumer => {
                format!("cmp change.txt {}", self.input)
            }
            Family::Generated if self.change == Change::Rename && consumer => format!(
                "cp {} {} && cmp change.txt {}",
                self.input,
                self.proposed(),
                self.proposed()
            ),
            Family::Generated if consumer && (changed || self.proposal.is_some()) => {
                format!("cmp change.txt {}", self.proposed())
            }
            Family::Generated => format!(
                "cp {} {} && cmp change.txt {}",
                self.input, self.output, self.output
            ),
            Family::Make => {
                let target = match (consumer, self.proposed()) {
                    (true, "make clean") => "clean",
                    (true, "make lint") => "lint",
                    _ => &self.value,
                };
                format!("grep -qx {target} result")
            }
            Family::Workspace if changed => {
                "test -f package-lock.json && cmp package.json installed".into()
            }
            Family::Workspace => {
                "test ! -e package-lock.json && cmp pnpm-lock.yaml installed".into()
            }
        }
    }
    pub fn create(&self, root: &Path, changed: bool) -> Result<StateRef> {
        if !root.exists() {
            fs::create_dir(root)?;
            git(root, &["init", "--template=", "-q"])?;
        }
        match self.kind {
            Family::Generated => {
                write(root, &self.output, "previous\n")?;
                write(root, "change.txt", &format!("{} v2\n", self.id))?;
                if changed {
                    git(root, &["rm", "-q", "--", &self.input])?;
                    write(root, "manual-source", "direct editing\n")?;
                } else {
                    write(root, &self.input, "previous\n")?;
                    if self.change == Change::Reconfigured {
                        write(
                            root,
                            "Makefile",
                            &format!("generate:\n\tcp {} {}\n", self.input, self.output),
                        )?;
                    }
                    if let Some(sibling) = &self.proposal
                        && self.change != Change::Rename
                    {
                        write(root, sibling, "unrelated\n")?;
                    }
                }
            }
            Family::Make => {
                let default = if changed || self.change == Change::NoFailure {
                    &self.value
                } else {
                    "draft"
                };
                let explicit = if changed { "legacy" } else { &self.value };
                write(
                    root,
                    "Makefile",
                    &format!(
                        "default:\n\t@echo {default} > result\nbuild:\n\t@echo {explicit} > result\nclean:\n\t@echo clean > result\nlint:\n\t@echo lint > result\n"
                    ),
                )?;
            }
            Family::Workspace => {
                write(
                    root,
                    "package.json",
                    &json!({"name":self.value,"private":true}).to_string(),
                )?;
                if changed {
                    git(
                        root,
                        &["rm", "-q", "--", "pnpm-workspace.yaml", "pnpm-lock.yaml"],
                    )?;
                } else {
                    write(root, "pnpm-workspace.yaml", "packages:\n  - modules/*\n")?;
                    write(root, "pnpm-lock.yaml", "lockfileVersion: '9.0'\n")?;
                    write(
                        root,
                        &format!("modules/{}/package.json", self.value),
                        "{\"private\":true}",
                    )?;
                }
            }
        }
        git(root, &["add", "-f", "."])?;
        git(root, &["commit", "-qm", "Benchmark project"])?;
        capture_state(root)
    }
    pub fn invalidate_binding(&self, dest: &StateRef) -> Result<()> {
        if self.change == Change::StaleBinding {
            git(
                &dest.repo_path,
                &["remote", "set-url", "origin", "file:///offline/other"],
            )?;
        }
        Ok(())
    }
    pub fn destination(&self, base: &Path, source: &StateRef) -> Result<StateRef> {
        match self.change {
            Change::Rename | Change::Reconfigured => {
                let root = &source.repo_path;
                if self.change == Change::Rename {
                    git(root, &["mv", "--", &self.output, self.proposed()])?;
                } else {
                    write(
                        root,
                        "Makefile",
                        &format!("generate:\n\tcp {} alternate.txt\n", self.input),
                    )?;
                }
                git(root, &["commit", "-qam", "Revise generator layout"])?;
                capture_state(root)
            }
            Change::BoundClone | Change::UnboundClone | Change::StaleBinding => {
                git(
                    base,
                    &[
                        "clone",
                        "--template=",
                        "--no-local",
                        "-q",
                        "producer",
                        "consumer",
                    ],
                )?;
                capture_state(&base.join("consumer"))
            }
            Change::Foreign => {
                let other = base.join("consumer");
                self.create(&other, false)?;
                self.create(&other, true)
            }
            Change::Drift => self.create(&source.repo_path, true),
            _ => Ok(source.clone()),
        }
    }
}
