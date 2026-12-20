// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::{
    bridge::recording::{capture_context, git},
    portable::{Document, ImportRequest, Observation, hash, invalid},
};
use serde_json::json;
use std::path::Path;

#[derive(Debug, Args)]
pub struct Projection {
    id: LessonId,
    /// Include the exact generated output and template names in this review.
    #[arg(long)]
    include_selectors: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Preview the v2 document. No selectors are disclosed by default.
    Review(Projection),
    /// Print a reviewed document to stdout for Git review.
    Export {
        #[command(flatten)]
        projection: Projection,
        #[arg(long)]
        review: String,
    },
    /// List local decisions and feedback for this checkout.
    List,
    /// Validate a filename under .hardknock/lessons without trusting it.
    Inspect { file: String },
    /// Inspect untrusted observations for a document. Never upgrades local evidence.
    Observations {
        file: String,
        #[arg(required=true,num_args=1..=64)]
        reports: Vec<String>,
    },
    /// Preview the exact local approval and binding.
    Plan(ImportRequest),
    /// Approve this reviewed document for this checkout.
    Import {
        #[command(flatten)]
        request: ImportRequest,
        #[arg(long)]
        approve: String,
    },
    /// Withdraw a local approval even if the file has disappeared.
    Revoke { id: String },
    /// Record a local observation and return a shareable contribution.
    Feedback {
        id: String,
        #[arg(value_enum)]
        outcome: Observation,
        #[arg(long)]
        lesson: Option<LessonId>,
    },
}

pub(super) fn checkout(repo: &Path, home: &Path) -> Result<PathBuf> {
    let root = git(repo, &["rev-parse", "--show-toplevel"])
        .ok_or_else(|| invalid("Select a Git checkout"))?;
    let root = PathBuf::from(root).canonicalize()?;
    if home.starts_with(&root) {
        return Err(invalid("Private home must be outside the checkout"));
    }
    Ok(root)
}
pub(super) fn execute(store: &Store, root: &Path, command: &Command) -> Result<Response> {
    let result = match command {
        Command::Review(p) | Command::Export { projection: p, .. } => {
            let doc =
                store.read_projection(|s| Document::project(s, &p.id, p.include_selectors))?;
            let token = hash(&("team-export/v2", &doc))?;
            if let Command::Export { review, .. } = command {
                if review != &token {
                    return Err(invalid(
                        "Review this lesson revision and selector choice again",
                    ));
                }
                serde_json::to_value(doc)?
            } else {
                json!({"review_digest":token,"document":doc})
            }
        }
        Command::Inspect { file } => store.inspect_team_document(root, file)?,
        Command::Observations { file, reports } => store.team_observations(root, file, reports)?,
        Command::Plan(request) => store.review_import(&capture_state(root)?, request, None)?,
        Command::Import { request, approve } => {
            store.review_import(&capture_state(root)?, request, Some(approve))?
        }
        Command::List => store.team_list(&capture_context(root, &Default::default())?.1)?,
        Command::Revoke { id } => store.revoke_team(root, id)?,
        Command::Feedback {
            id,
            outcome,
            lesson,
        } => store.team_feedback(
            &capture_context(root, &Default::default())?.1,
            id,
            *outcome,
            lesson.as_ref(),
        )?,
    };
    Ok(Response::Maintenance { result })
}
