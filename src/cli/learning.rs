// SPDX-License-Identifier: Apache-2.0
//! Private review actions are independent of execution and hook installation.
use super::*;
use crate::store::{LearningMode, ReviewAction};
use serde_json::{Value, json};

#[derive(Debug, Subcommand)]
pub enum LearningCommand {
    /// Change local correction discovery and delivery across this private home.
    Mode {
        #[arg(value_enum)]
        mode: LearningMode,
    },
    /// Show one actionable item per distinct correction pattern.
    Inbox,
    /// Hide this pattern until its evidence materially changes.
    Dismiss { id: LessonId },
    /// Hide this pattern from review until explicitly restored.
    Suppress { id: LessonId },
    /// Defer this pattern for a bounded number of days.
    Snooze {
        id: LessonId,
        #[arg(long,default_value_t=7,value_parser=clap::value_parser!(u32).range(1..=365))]
        days: u32,
    },
    /// Remove review filters for a pattern.
    Restore { id: LessonId },
    /// Preview an exact local check. Repeat with --approve DIGEST to trust it.
    Verify {
        #[arg(long, required = true)]
        check: Vec<String>,
        #[arg(long)]
        approve: Option<String>,
    },
    /// Withdraw local verification consent for this checkout.
    Revoke,
}

pub(super) fn execute(
    store: &Store,
    cmd: &LearningCommand,
    repo: &std::path::Path,
) -> Result<Value> {
    use LearningCommand::*;
    match cmd {
        Mode { mode } => store.set_learning_mode(*mode),
        Inbox => store.review_inbox(),
        Dismiss { id } => store.review_action(id, ReviewAction::Dismiss),
        Suppress { id } => store.review_action(id, ReviewAction::Suppress),
        Restore { id } => store.review_action(id, ReviewAction::Restore),
        Snooze { id, days } => store.review_action(id, ReviewAction::Snooze(*days)),
        Verify { check, approve } => {
            let state = capture_state(repo)?;
            if store.home.starts_with(&state.repo_path) || state.repo_path.starts_with(&store.home)
            {
                return Err(Error::Intervention(
                    "Use a private home outside the project".into(),
                ));
            }
            store.review_verifier(&state.repo_path, check, approve.as_deref())
        }
        Revoke => store.revoke_verifier(&repo.canonicalize()?),
    }
}

pub(super) fn status(
    store: &Store,
    init: Option<&crate::core::StateRef>,
    repo: &std::path::Path,
) -> Result<Value> {
    let mut counts = store.status_counts()?;
    counts["learning"] = store.learning_summary()?;
    counts["connections"] = crate::setup::connections(&store.home)?;
    if let Some(state) = init {
        let context =
            ExperienceContext::capture(state, &state.repo_path, EnvironmentMode::Controlled)?;
        let mut checks = Vec::new();
        for (marker, check) in [
            ("Cargo.toml", "cargo test"),
            ("pnpm-workspace.yaml", "pnpm test"),
            ("package.json", "npm test"),
            ("go.mod", "go test ./..."),
            ("pyproject.toml", "python3 -m pytest"),
            ("Makefile", "make test"),
        ] {
            if context.markers.iter().any(|s| s == marker)
                && !(marker == "package.json" && checks.contains(&"pnpm test"))
            {
                checks.push(check)
            }
        }
        let verification = store.verifier_status(&state.repo_path)?;
        let preview = if matches!(verification, "unconfigured" | "stale")
            && let [check] = checks.as_slice()
        {
            store
                .review_verifier(&state.repo_path, &[check.to_string()], None)
                .ok()
        } else {
            None
        };
        counts["project"] = json!({"path":state.repo_path,"markers":context.markers,"suggested_checks":checks,
            "verification":verification,"preview":preview});
    } else if let Ok(root) = repo.canonicalize() {
        counts["project"] = json!({"verification":store.verifier_status(&root)?});
    }
    if let Ok(root) = repo.canonicalize() {
        counts["diagnostics"] = store.capture_diagnostics(&root)?;
    }
    Ok(counts)
}

pub(super) fn print_status(counts: &Value, out: &mut impl Write) -> Result<()> {
    let info = &counts["learning"];
    writeln!(
        out,
        "Learning mode  {}",
        info["mode"].as_str().unwrap_or("unknown")
    )?;
    if let Some(agents) = counts["connections"]["agents"].as_array() {
        for agent in agents {
            if agent["managed"] == true || agent["available"] == true {
                writeln!(
                    out,
                    "{}  {}",
                    agent["agent"].as_str().unwrap_or_default(),
                    agent["state"].as_str().unwrap_or_default()
                )?;
            }
        }
    }
    writeln!(
        out,
        "{} sessions observed · {} verified lessons · {} patterns ready for review",
        info["sessions"], info["verified"], info["review_items"]
    )?;
    writeln!(
        out,
        "{} events · {} checked failures · {} candidate corrections",
        info["events"], info["observed_failures"], info["candidate_corrections"]
    )?;
    writeln!(
        out,
        "{} Bridge matches · {} advice deliveries · {} observed applications · {} applications followed by passing checks",
        info["retrieved"],
        info["advice_deliveries"],
        info["followed"],
        info["passed_after_application"]
    )?;
    if info["review_items"].as_u64().unwrap_or_default() > 0 {
        writeln!(out, "Review with hardknock learning inbox")?
    }
    if let Some(project) = counts.get("project") {
        writeln!(
            out,
            "Verification  {}",
            project["verification"].as_str().unwrap_or_default()
        )?;
        if project["verification"] == "unconfigured" || project["verification"] == "stale" {
            if let (Some(digest), Some(check)) = (
                project["preview"]["approval_digest"].as_str(),
                project["suggested_checks"][0].as_str(),
            ) {
                writeln!(
                    out,
                    "Review {check} and its inputs. This runs on the host after completed runs and up to eight matching native checkpoints per session ({}s per check).",
                    project["preview"]["plan"]["timeout_seconds"]
                )?;
                writeln!(
                    out,
                    "Inspect with hardknock learning verify --check '{check}'"
                )?;
                writeln!(
                    out,
                    "If trusted, run hardknock learning verify --check '{check}' --approve {digest}"
                )?;
            } else {
                for check in project["suggested_checks"].as_array().into_iter().flatten() {
                    writeln!(
                        out,
                        "Preview a trusted check with hardknock learning verify --check '{}'",
                        check.as_str().unwrap_or_default()
                    )?;
                }
            }
        }
        if !counts["connections"]["agents"]
            .as_array()
            .is_some_and(|agents| agents.iter().any(|a| a["managed"] == true))
        {
            writeln!(
                out,
                "Connect with hardknock connect --agent claude or hardknock connect --agent codex"
            )?;
        }
        if let Some(reason) = counts["diagnostics"]["discovery"].as_str() {
            writeln!(out, "Capture  {reason}")?;
        }
        if let Some(reason) = counts["diagnostics"]["delivery"].as_str() {
            writeln!(out, "Advice   {reason}")?;
        }
    }
    Ok(())
}

pub(super) fn print_connection(result: &Value, out: &mut impl Write) -> Result<()> {
    if result["operation"] == "uninstall" {
        writeln!(out, "Managed setup removed. Private evidence retained.")?;
    } else {
        let agents = result["plan"]["agents"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>();
        if agents.is_empty() {
            writeln!(
                out,
                "No agent selected. Check executable availability with hardknock connections."
            )?
        } else {
            writeln!(out, "Managed setup for {}", agents.join(", "))?
        }
        if agents.contains(&"codex") {
            writeln!(
                out,
                "Run a Codex task with hardknock integrate codex run 'TASK'"
            )?
        }
        for agent in result["plan"]["detection"]["agents"]
            .as_array()
            .into_iter()
            .flatten()
        {
            if let Some(name) = agent["name"].as_str()
                && agents.contains(&name)
                && agent["found"] == false
            {
                writeln!(out, "Missing {name} executable on PATH.")?;
            }
        }
        if result["ready"] != true || result["exit_code"] != 0 {
            writeln!(
                out,
                "Check readiness with hardknock doctor --strict and hardknock connections."
            )?;
        }
    }
    writeln!(
        out,
        "Binary  {}",
        result["executable"].as_str().unwrap_or_default()
    )?;
    for warning in result["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        writeln!(out, "{warning}")?;
    }
    Ok(())
}
