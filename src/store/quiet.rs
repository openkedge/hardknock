// SPDX-License-Identifier: Apache-2.0
//! Private learning controls. Review preferences never modify the evidence ledger.
use super::{EpistemicStore, Store};
use crate::{
    Error, Result,
    bridge::{config::Config, recording::git},
    core::LessonId,
    epistemic::ExperienceActivationState,
    evaluation::EvaluationSpec,
    lesson::{EvidenceRef, EvidenceRelationship, Lesson, LessonStatus},
    reflection::correction::Trigger,
};
use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum, Default)]
#[serde(rename_all = "snake_case")]
pub enum LearningMode {
    Off,
    Observe,
    Suggest,
    #[default]
    Verified,
}
impl LearningMode {
    pub(crate) fn discovers(self) -> bool {
        matches!(self, Self::Suggest | Self::Verified)
    }
}
pub enum ReviewAction {
    Dismiss,
    Suppress,
    Snooze(u32),
    Restore,
}

fn digest(value: &impl Serialize) -> Result<String> {
    Ok(blake3::hash(&serde_json::to_vec(value)?)
        .to_hex()
        .to_string())
}

#[derive(Default)]
struct Pattern {
    candidates: Vec<(LessonId, String)>,
    evidence: BTreeSet<String>,
    resolved: BTreeSet<String>,
}

fn key(lesson: &Lesson) -> Result<Option<String>> {
    let Some(Trigger::Correction { detector, .. }) = &lesson.trigger else {
        return Ok(None);
    };
    if lesson.avoid.is_none()
        || lesson.prefer.is_none()
        || lesson.avoid == lesson.prefer
        || lesson.context_match.repository.is_none()
    {
        return Ok(None);
    }
    digest(&(
        &lesson.context_match,
        detector,
        &lesson.avoid,
        &lesson.prefer,
    ))
    .map(Some)
}

impl Store {
    pub fn learning_mode(&self) -> Result<LearningMode> {
        let raw: Option<String> = self
            .connection
            .query_row("SELECT mode FROM learning_settings WHERE id=1", [], |r| {
                r.get(0)
            })
            .optional()?;
        match raw {
            Some(s) => Ok(serde_json::from_value(Value::String(s))?),
            None => Ok(LearningMode::default()),
        }
    }

    pub fn set_learning_mode(&self, mode: LearningMode) -> Result<Value> {
        let value = serde_json::to_value(mode)?;
        self.connection.execute("INSERT INTO learning_settings(id,mode) VALUES(1,?1) ON CONFLICT(id) DO UPDATE SET mode=excluded.mode",[value.as_str().expect("mode label")])?;
        Ok(
            json!({"mode":mode,"automatic_replay":false,"delivery_refresh":"next context request or new session"}),
        )
    }

    fn patterns(&self) -> Result<BTreeMap<String, Pattern>> {
        let mut groups = BTreeMap::<String, Pattern>::new();
        for l in self.all_lessons()? {
            let Some(pattern) = key(&l)? else { continue };
            let source = self.experience(&l.source_experience)?;
            if source.evaluation.spec.checks.is_empty()
                || source.outcome != crate::experience::Outcome::Failure
            {
                continue;
            }
            let evidence = digest(&(
                &source.context.environment.facts,
                &source.evaluation.spec,
                &source.context.environment.fingerprint,
            ))?;
            let group = groups.entry(pattern).or_default();
            if l.status != LessonStatus::Candidate {
                group.resolved.insert(evidence);
                continue;
            }
            if self.causal_artifact_quarantined(&l.id.to_string())?
                || matches!(
                    self.lesson_activation_state(&l.id)?,
                    ExperienceActivationState::Disabled | ExperienceActivationState::Quarantined
                )
            {
                continue;
            }
            group.evidence.insert(evidence.clone());
            group.candidates.push((l.id, evidence));
        }
        Ok(groups)
    }

    pub fn review_action(&self, id: &LessonId, action: ReviewAction) -> Result<Value> {
        let lesson = self.lesson(id)?;
        let pattern = key(&lesson)?.ok_or_else(|| {
            Error::InvalidInput("Select a correction from the learning inbox".into())
        })?;
        let mut snoozed = None;
        let mut dismissed = None;
        let mut suppressed = false;
        let label = match action {
            ReviewAction::Restore => {
                self.connection
                    .execute("DELETE FROM learning_reviews WHERE pattern=?1", [&pattern])?;
                return Ok(json!({"pattern":pattern,"action":"restored"}));
            }
            ReviewAction::Dismiss => {
                let groups = self.patterns()?;
                let group = groups
                    .get(&pattern)
                    .ok_or_else(|| Error::InvalidInput("Missing correction evidence".into()))?;
                dismissed = Some(serde_json::to_string(&group.evidence)?);
                "dismissed"
            }
            ReviewAction::Suppress => {
                suppressed = true;
                "suppressed"
            }
            ReviewAction::Snooze(days) => {
                if !(1..=365).contains(&days) {
                    return Err(Error::InvalidInput("Choose 1 to 365 days".into()));
                }
                snoozed = Some((Utc::now() + chrono::Duration::days(i64::from(days))).timestamp());
                "snoozed"
            }
        };
        self.connection.execute("INSERT INTO learning_reviews(pattern,dismissed_evidence,snoozed_until,suppressed) VALUES(?1,?2,?3,?4)
            ON CONFLICT(pattern) DO UPDATE SET dismissed_evidence=excluded.dismissed_evidence,snoozed_until=excluded.snoozed_until,suppressed=excluded.suppressed",
            params![pattern,dismissed,snoozed,suppressed])?;
        Ok(json!({"pattern":pattern,"action":label,"until":snoozed}))
    }

    pub fn review_inbox(&self) -> Result<Value> {
        let mut items = vec![];
        let groups = self.patterns()?;
        let mut review=self.connection.prepare("SELECT dismissed_evidence,snoozed_until,suppressed FROM learning_reviews WHERE pattern=?1")?;
        for (pattern, group) in &groups {
            if group.evidence.is_subset(&group.resolved) {
                continue;
            }
            let state = review
                .query_row([pattern], |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, bool>(2)?,
                    ))
                })
                .optional()?;
            let mut excluded = group.resolved.clone();
            if let Some((dismissed, until, suppressed)) = state {
                if suppressed || until.is_some_and(|t| t > Utc::now().timestamp()) {
                    continue;
                }
                if let Some(previous) = dismissed {
                    excluded.extend(serde_json::from_str::<BTreeSet<String>>(&previous)?);
                }
            }
            if let Some((id, _)) = group
                .candidates
                .iter()
                .rev()
                .find(|(_, e)| !excluded.contains(e))
            {
                let lesson = self.lesson(id)?;
                items.push(json!({"lesson":id,"pattern":pattern,"claim":lesson.claim,
                    "candidate_count":group.candidates.len(),"distinct_evidence":group.evidence.len(),
                    "inspect":format!("hardknock experiment plan --lesson {id}")}));
            }
        }
        Ok(json!({"patterns":groups.len(),"items":items}))
    }

    pub fn learning_summary(&self) -> Result<Value> {
        let count = |sql: &str| self.connection.query_row(sql, [], |r| r.get::<_, i64>(0));
        let inbox = self.review_inbox()?;
        let mut verified = 0;
        for lesson in self.all_lessons()? {
            if matches!(
                lesson.status,
                LessonStatus::CounterfactuallySupported | LessonStatus::Validated
            ) && !self.causal_artifact_quarantined(&lesson.id.to_string())?
                && !matches!(
                    self.lesson_activation_state(&lesson.id)?,
                    ExperienceActivationState::Disabled | ExperienceActivationState::Quarantined
                )
                && lesson.evidence.iter().rev().find_map(|e| match e {
                    EvidenceRef::Trial { relationship, .. } => Some(relationship),
                    _ => None,
                }) == Some(&EvidenceRelationship::Supports)
            {
                verified += 1;
            }
        }
        let (delivered,followed,passed):(i64,i64,i64)=self.connection.query_row(
            "WITH a AS (SELECT json_extract(l.data,'$.delivered') delivered,
             json_extract(l.data,'$.influence')='applied' AND json_extract(l.data,'$.verification')='observed' followed,
             json_extract(e.data,'$.outcome')='success' passed
             FROM lesson_applications l JOIN experiences e ON l.experience_id=e.id)
             SELECT COUNT(*) FILTER (WHERE delivered),COUNT(*) FILTER (WHERE delivered AND followed),
             COUNT(*) FILTER (WHERE delivered AND followed AND passed) FROM a",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        Ok(
            json!({"mode":self.learning_mode()?,"sessions":count("SELECT COUNT(*) FROM bridge_sessions")?,
            "events":count("SELECT COUNT(*) FROM bridge_events")?,"episodes":count("SELECT COUNT(*) FROM learning_episodes")?,
            "patterns":inbox["patterns"],"review_items":inbox["items"].as_array().map_or(0,Vec::len),
            "verified":verified,"delivered":delivered,"followed":followed,"passed_after_application":passed}),
        )
    }
}

// A local approval is deliberately stricter than the legacy, explicitly
// configured private evaluator. Never search a repository for commands.
fn verifier_plan(root: &Path, checks: &[String], timeout: u64) -> Result<Value> {
    EvaluationSpec {
        checks: checks.to_vec(),
    }
    .validate()?;
    if checks.is_empty()
        || checks.len() > 8
        || checks
            .iter()
            .any(|s| s.len() > 8192 || s != &crate::bridge::privacy::redact(s, 8192))
    {
        return Err(Error::InvalidInput(
            "Use one to eight bounded, nonsecret checks".into(),
        ));
    }
    let head = git(root, &["rev-parse", "HEAD^{commit}"])
        .ok_or_else(|| Error::Intervention("Cannot verify Git snapshot".into()))?;
    let mut markers = BTreeMap::new();
    for name in crate::experience::MARKERS.iter().copied().chain([
        "Cargo.lock",
        "package-lock.json",
        "pnpm-lock.yaml",
        "yarn.lock",
        "go.sum",
        "build.rs",
        "pytest.ini",
        "setup.cfg",
        "tox.ini",
    ]) {
        match std::fs::symlink_metadata(root.join(name)) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
            Ok(_) => {}
        }
        let bytes = crate::episode::bounded_file(root, name, 1024 * 1024).ok_or_else(|| {
            Error::Intervention(format!("Cannot verify bounded regular file {name}"))
        })?;
        markers.insert(name, blake3::hash(&bytes).to_hex().to_string());
    }
    let shell = crate::store::artifact(Path::new("/bin/sh"))?;
    Ok(
        json!({"schema":1,"root":root,"commit":head,"configuration":markers,"checks":checks,
        "timeout_seconds":timeout,"shell":shell.blake3,"environment":"inherited","workspace":"live checkout",
        "warning":"These checks run on the host after completed Bridge runs. Review all project code they invoke."}),
    )
}

impl Store {
    pub fn review_verifier(
        &self,
        root: &Path,
        checks: &[String],
        approval: Option<&str>,
    ) -> Result<Value> {
        let cfg = Config::load(&self.home)?.bridge;
        if cfg.evaluators.contains_key(root.to_string_lossy().as_ref()) {
            return Err(Error::Intervention(
                "Remove the existing private bridge.evaluators entry before using reviewed checks"
                    .into(),
            ));
        }
        let plan = verifier_plan(root, checks, cfg.evaluator_timeout_secs)?;
        let token = digest(&plan)?;
        if let Some(approval) = approval {
            if approval != token {
                return Err(Error::Intervention(
                    "Verification plan changed. Review the current plan before approval.".into(),
                ));
            }
            self.connection.execute(
                "INSERT INTO learning_verifiers(root,checks,approval) VALUES(?1,?2,?3)
                ON CONFLICT(root) DO UPDATE SET checks=excluded.checks,approval=excluded.approval",
                params![
                    root.to_string_lossy(),
                    serde_json::to_string(checks)?,
                    token
                ],
            )?;
        }
        Ok(json!({"plan":plan,"approval_digest":token,"approved":approval.is_some()}))
    }
    pub fn revoke_verifier(&self, root: &Path) -> Result<Value> {
        let removed = self.connection.execute(
            "DELETE FROM learning_verifiers WHERE root=?1",
            [root.to_string_lossy()],
        )?;
        Ok(json!({"removed":removed==1}))
    }
    pub fn verifier_status(&self, root: &Path) -> Result<&'static str> {
        Ok(self.verifier(root, &Config::load(&self.home)?.bridge)?.0)
    }
    pub(crate) fn verifier(
        &self,
        root: &Path,
        config: &crate::bridge::config::BridgeConfig,
    ) -> Result<(&'static str, Vec<String>)> {
        let path = root.to_string_lossy();
        let prior = self
            .connection
            .query_row(
                "SELECT checks,approval FROM learning_verifiers WHERE root=?1",
                [&path],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?;
        if let Some((raw, token)) = prior {
            let checks: Vec<String> = serde_json::from_str(&raw)?;
            if !config.evaluators.contains_key(path.as_ref())
                && verifier_plan(root, &checks, config.evaluator_timeout_secs)
                    .and_then(|v| digest(&v))
                    .is_ok_and(|hash| hash == token)
            {
                return Ok(("approved", checks));
            }
            return Ok(("stale", vec![]));
        }
        match config.evaluators.get(path.as_ref()) {
            Some(checks) if !checks.is_empty() => Ok(("private_config", checks.clone())),
            _ => Ok(("unconfigured", vec![])),
        }
    }
}
