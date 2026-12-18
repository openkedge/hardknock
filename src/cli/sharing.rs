// SPDX-License-Identifier: Apache-2.0
//! A narrow, advisory export. Never serialize a Lesson or free-form command.
use super::*;
use crate::{
    epistemic::ExperienceActivationState,
    lesson::LessonStatus,
    reflection::correction::{Detector, Trigger},
    store::EpistemicStore,
};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Format {
    Team,
    Kedgespec,
}

fn projection(lesson: &Lesson, detector: &Detector, format: Format) -> Value {
    let (topic, action, fact) = match detector {
        Detector::GeneratedFile { .. } => ("generated-file", "edit_file", "uses_source_template"),
        Detector::PackageManager => ("package-manager", "install_dependencies", "uses_pnpm"),
        Detector::BuildSystem => ("build-system", "build_project", "uses_make_build"),
    };
    match format {
        Format::Team => json!({
            "schema":"hardknock.team-lesson/v1", "topic":topic, "revision":lesson.version,
            "scope":"this_repository", "evidence":"controlled_replay", "advisory":true,
            "advice":detector.advice(),
            "conditions":match detector {
                Detector::GeneratedFile {..} => "Changes to generated output that regeneration overwrites",
                Detector::PackageManager => "Installing dependencies with pnpm-workspace.yaml",
                Detector::BuildSystem => "Building with a Makefile that defines make build",
            },
        }),
        Format::Kedgespec => json!({
            "api":"kedgespec/v0.8", "kind":"governance", "unit":format!("hardknock-{topic}"),
            "revision":format!("lesson-{}",lesson.version), "actions":[action],
            "facts":{"lesson_applies":"boolean", (fact):"boolean"},
            "tenets":[{"id":format!("prefer-{topic}-correction"),"when":"fact.lesson_applies",
                "prefer":format!("fact.{fact}"),"over":format!("not fact.{fact}"),"advice":detector.advice()}],
        }),
    }
}

pub(super) fn share(
    store: &Store,
    id: &LessonId,
    format: Format,
    review: Option<&str>,
) -> Result<Response> {
    let (document, version) = store.read_projection(|store| {
        let lesson = store.lesson(id)?;
        let Some(Trigger::Correction { detector, .. }) = &lesson.trigger else {
            return Err(Error::Intervention(
                "Only detected corrections have a portable projection. See lessons explain.".into(),
            ));
        };
        if !matches!(
            lesson.status,
            LessonStatus::CounterfactuallySupported | LessonStatus::Validated
        ) || store.lesson_activation_state(id)? != ExperienceActivationState::Active
            || store.causal_artifact_quarantined(&id.to_string())?
            || store
                .lesson_evidence_summary(id)?
                .controlled_supports
                .is_empty()
        {
            return Err(Error::Intervention(
                "Sharing requires an active lesson supported by controlled replay.".into(),
            ));
        }
        Ok((projection(&lesson, detector, format), lesson.version))
    })?;
    let digest = blake3::hash(&serde_json::to_vec(&(id, version, &document))?)
        .to_hex()
        .to_string();
    let result = match review {
        None => json!({"document":document, "review_digest":digest}),
        Some(approved) if approved == digest => document,
        Some(_) => {
            return Err(Error::Intervention(
                "Review digest differs. Review this revision and format again.".into(),
            ));
        }
    };
    Ok(Response::Maintenance { result })
}
