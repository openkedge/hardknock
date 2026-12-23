// SPDX-License-Identifier: Apache-2.0
use super::Store;
use crate::{
    Error, Result,
    episode::{Checkpoint, Classification, Episode, MAX_ATTEMPTS, Reason, compare},
    experience::{Experience, Outcome},
    lesson::{EvidenceRef, EvidenceRelationship, HeuristicConfidence, Lesson, LessonStatus},
    reflection::{ManualReflection, ReflectionProvider, correction::Trigger},
};
use rusqlite::{Transaction, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize)]
struct Entry {
    checkpoint: Checkpoint,
    episode: Episode,
}

fn boundary(a: &Checkpoint, b: &Checkpoint) -> Option<Reason> {
    if a.end != b.start {
        Some(Reason::IncompleteSnapshot)
    } else if a.attempt.task_digest != b.attempt.task_digest {
        Some(Reason::AmbiguousTask)
    } else if a.attempt.initial_tree != b.attempt.initial_tree {
        Some(Reason::ChangedRepository)
    } else if a.attempt.checks_digest != b.attempt.checks_digest {
        Some(Reason::ChangedCriteria)
    } else if a.attempt.environment_digest != b.attempt.environment_digest {
        Some(Reason::ChangedEnvironment)
    } else {
        None
    }
}

impl Store {
    pub(crate) fn has_episode_lesson(
        &self,
        experience: &crate::core::ExperienceId,
    ) -> Result<bool> {
        Ok(self.connection.query_row("SELECT EXISTS(SELECT 1 FROM learning_episodes WHERE experience_id=?1 AND lesson_id IS NOT NULL)",[experience.to_string()],|r|r.get(0))?)
    }

    pub(super) fn insert_episode(
        &self,
        tx: &Transaction<'_>,
        session: &str,
        exp: &Experience,
        point: Checkpoint,
    ) -> Result<()> {
        let id = format!(
            "episode-{}",
            blake3::hash(format!("{session}:{}", exp.id).as_bytes()).to_hex()
        );
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM learning_episodes WHERE id=?1)",
            [&id],
            |r| r.get::<_, bool>(0),
        )? {
            return Ok(());
        }
        let mut episode = Episode {
            id,
            session_digest: blake3::hash(session.as_bytes()).to_hex().to_string(),
            attempts: vec![point.attempt.clone()],
            classification: Classification::Observed,
            reason: point.reason,
            lesson: None,
            replay_available: false,
            provenance: "bridge_actions_and_local_evaluator_v1".into(),
        };
        if episode.reason.is_none() && self.learning_mode()?.discovers() {
            if exp.outcome == Outcome::Failure {
                episode.reason = Some(Reason::AwaitingCorrection);
            } else {
                episode.reason =
                    self.attribute_correction(tx, session, exp, &point, &mut episode)?;
            }
        }
        if episode.reason.is_some()
            && episode.classification == Classification::Observed
            && !matches!(
                episode.reason,
                Some(Reason::AwaitingCorrection | Reason::MissingFailure | Reason::MissingCheck)
            )
        {
            episode.classification = Classification::Inconclusive;
        }
        let entry = Entry {
            checkpoint: point,
            episode,
        };
        tx.execute("INSERT INTO learning_episodes(id,session_id,experience_id,lesson_id,data) VALUES(?1,?2,?3,?4,?5)",
            params![entry.episode.id,session,exp.id.to_string(),entry.episode.lesson.as_ref().map(ToString::to_string),serde_json::to_string(&entry)?])?;
        Ok(())
    }

    fn attribute_correction(
        &self,
        tx: &Transaction<'_>,
        session: &str,
        exp: &Experience,
        point: &Checkpoint,
        episode: &mut Episode,
    ) -> Result<Option<Reason>> {
        let mut failures = Vec::new();
        let mut stmt=tx.prepare(
            "SELECT data FROM learning_episodes WHERE session_id=?1 ORDER BY sequence DESC LIMIT ?2"
        )?;
        let mut issue = None;
        for row in stmt.query_map(params![session, MAX_ATTEMPTS as i64], |r| {
            r.get::<_, String>(0)
        })? {
            let prior = serde_json::from_str::<Entry>(&row?)?.checkpoint;
            if prior.attempt.evaluation != Outcome::Failure {
                break;
            }
            issue = prior
                .reason
                .or_else(|| boundary(&prior, failures.last().unwrap_or(point)));
            let stop = prior.clean_start || issue.is_some();
            failures.push(prior);
            if stop {
                break;
            }
        }
        failures.reverse();
        episode.attempts = failures
            .iter()
            .chain([point])
            .map(|p| p.attempt.clone())
            .collect();
        if issue.is_some() {
            return Ok(issue);
        }
        let Some(first) = failures.first() else {
            return Ok(Some(Reason::MissingFailure));
        };
        if failures.len() >= MAX_ATTEMPTS {
            return Ok(Some(Reason::BudgetExceeded));
        }
        if !first.clean_start {
            return Ok(Some(Reason::DirtyStart));
        }
        if failures
            .iter()
            .any(|p| p.changes != first.changes || p.files != first.files)
        {
            return Ok(Some(Reason::ConflictingCorrections));
        }
        let correction = match compare(first, point, &exp.context.markers) {
            Ok(c) => c,
            Err(reason) => return Ok(Some(reason)),
        };
        let source = self.experience(&first.attempt.experience)?;
        if source.starting_state != exp.starting_state {
            return Ok(Some(Reason::ChangedRepository));
        }
        episode.classification = Classification::Candidate;
        let Some((avoid, prefer)) = correction.scripts else {
            return Ok(Some(Reason::NoReplayRecipe));
        };
        let mut hypothesis = ManualReflection {
            claim: correction.detector.advice().into(),
            avoid,
            prefer,
        }
        .reflect(&source)?
        .remove(0);
        hypothesis.generated_by.kind = "bridge-episode-v1".into();
        hypothesis.rationale = format!(
            "{} links independently checked attempts. Test the complete alternative sequence before recommending it.",
            episode.id
        );
        hypothesis.trigger = Some(Trigger::Correction {
            corrected: exp.id.clone(),
            detector: correction.detector,
            task_hash: point.attempt.task_digest.clone(),
            installer: None,
        });
        let lesson = Lesson::candidate(&hypothesis, &HeuristicConfidence);
        // Checking feasibility creates no Reality, command or experiment record.
        if crate::experiment::CounterfactualPlan::from_lesson(&source, &lesson).is_err() {
            return Ok(Some(Reason::NoReplayRecipe));
        }
        self.insert_hypothesis(&hypothesis)?;
        self.insert_candidate(tx, &lesson)?;
        episode.lesson = Some(lesson.id);
        episode.replay_available = true;
        Ok(None)
    }

    pub fn episode_report(&self, id: Option<&str>, candidates: bool) -> Result<Value> {
        let mut stmt = self.connection.prepare(
            "SELECT e.data FROM learning_episodes e LEFT JOIN lessons l ON l.id=e.lesson_id
             WHERE (?1 IS NULL OR e.id=?1)
               AND (?2=0 OR (json_extract(e.data,'$.episode.classification')='candidate'
                    AND (e.lesson_id IS NULL OR json_extract(l.data,'$.status')='candidate')))
             ORDER BY e.sequence DESC LIMIT 128",
        )?;
        let mut episodes = vec![];
        for row in stmt.query_map(params![id, candidates], |r| r.get::<_, String>(0))? {
            let mut episode = serde_json::from_str::<Entry>(&row?)?.episode;
            if let Some(lesson) = &episode.lesson {
                let lesson = self.lesson(lesson)?;
                let last = lesson.evidence.iter().rev().find_map(|e| match e {
                    EvidenceRef::Trial { relationship, .. } => Some(relationship),
                    _ => None,
                });
                match (lesson.status, last) {
                    (LessonStatus::Contradicted, _) => {
                        episode.classification = Classification::Contradicted
                    }
                    (_, Some(EvidenceRelationship::Inconclusive)) => {
                        episode.classification = Classification::Inconclusive;
                        episode.reason = Some(Reason::NonReproducible);
                    }
                    (
                        LessonStatus::CounterfactuallySupported | LessonStatus::Validated,
                        Some(EvidenceRelationship::Supports),
                    ) => episode.classification = Classification::ReplaySupported,
                    (LessonStatus::Retired, _) => episode.replay_available = false,
                    _ => {}
                }
                if candidates && episode.classification != Classification::Candidate {
                    continue;
                }
            }
            if id.is_some() {
                return Ok(json!(episode));
            }
            episodes.push(episode);
        }
        if id.is_some() {
            return Err(Error::NotFound("Unknown episode".into()));
        }
        Ok(json!({"episodes":episodes}))
    }
}
