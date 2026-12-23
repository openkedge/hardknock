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

    /// Local diagnostics expose counts and fixed reasons, never task text,
    /// tool arguments, output or host session identifiers.
    pub fn capture_diagnostics(&self, root: &Path) -> Result<Value> {
        use crate::episode::Reason;
        let row:Option<(String,i64,Option<String>,Option<String>)>=self.connection.query_row(
            "SELECT id,json_array_length(data,'$.actions'),json_extract(data,'$.native.issue'),
            (SELECT json_extract(e.data,'$.episode.reason') FROM learning_episodes e WHERE e.session_id=bridge_sessions.id ORDER BY sequence DESC LIMIT 1)
            FROM bridge_sessions WHERE json_extract(data,'$.cwd')=?1
            ORDER BY (SELECT MAX(sequence) FROM bridge_events WHERE session_id=bridge_sessions.id) DESC LIMIT 1",
            [root.to_string_lossy()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?;
        let Some((id, actions, issue, episode)) = row else {
            return Ok(
                json!({"events":0,"discovery":"No sessions here yet. Check connections and start a fresh agent session."}),
            );
        };
        let reason: Option<Reason> = issue
            .or(episode)
            .and_then(|s| serde_json::from_value(json!(s)).ok());
        let (events,episodes):(i64,i64)=self.connection.query_row(
            "SELECT COUNT(*),(SELECT COUNT(*) FROM learning_episodes WHERE session_id=?1) FROM bridge_events WHERE session_id=?1",
            [&id],|r|Ok((r.get(0)?,r.get(1)?)))?;
        let mode = self.learning_mode()?;
        let discovery = match (mode, self.verifier_status(root)?, reason) {
            (LearningMode::Off, _, _) => "Learning is off.",
            (LearningMode::Observe, _, _) => {
                "Observation only. Use suggest or verified for discovery."
            }
            (_, "stale", _) | (_, _, Some(Reason::StaleApproval)) => {
                "Check inputs changed. Review verification again."
            }
            (_, "unconfigured", _) | (_, _, Some(Reason::MissingCheck)) => {
                "No trusted check. Inspect suggestions with hardknock init."
            }
            (_, _, Some(Reason::AwaitingCorrection)) => {
                "Failure recorded. Correct it and repeat the same check."
            }
            (_, _, Some(Reason::NoReplayRecipe)) => {
                "Observed edit lacks a reproducible input. Inspect episodes."
            }
            (_, _, Some(Reason::AmbiguousTask)) => {
                "No stable task. Begin a new prompt before editing."
            }
            (_, _, Some(Reason::MissingFailure)) => {
                "No comparable failed attempt preceded this check."
            }
            (_, _, Some(Reason::CheckDisagreement)) => {
                "Host and independent check disagree. Inspect the evaluator."
            }
            (_, _, Some(_)) => {
                "Attribution withheld. Inspect the last reason with hardknock episodes list."
            }
            (_, _, None) if actions == 0 => "Session connected. Waiting for tool events.",
            (_, "private_config", None) if episodes == 0 => {
                "Private evaluator runs at completion only."
            }
            (_, _, None) if episodes == 0 => {
                "Tools observed. Run the final approved check at the project root."
            }
            _ => "Checked episode recorded. Inspect hardknock learning inbox.",
        };
        let (hits,sent,quiet):(i64,i64,i64)=self.connection.query_row(
            "SELECT COALESCE(json_extract(data,'$.retrieved'),0),COALESCE(json_extract(data,'$.count'),0),COALESCE(json_extract(data,'$.suppressed'),0)
            FROM bridge_events WHERE session_id=?1 AND kind IN ('action_proposed','experience_injected')
            ORDER BY sequence DESC LIMIT 1",[&id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?.unwrap_or_default();
        let delivery = if mode != LearningMode::Verified {
            "Verified delivery is disabled."
        } else if quiet > 0 {
            "Repeated advice suppressed."
        } else if sent > 0 {
            "Advice delivered. Check subsequent outcomes separately."
        } else if hits > 0 {
            "Match withheld. Check host interception, rejection and context budgets."
        } else {
            "No eligible match. Inspect lessons search with the exact --target or --action."
        };
        Ok(
            json!({"events":events,"actions":actions,"episodes":episodes,"reason":reason,"discovery":discovery,"delivery":delivery}),
        )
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
        let (retrieved,advice_deliveries,suppressed):(i64,i64,i64)=self.connection.query_row(
            "SELECT COALESCE(SUM(json_extract(data,'$.retrieved')),0),COALESCE(SUM(json_extract(data,'$.count')),0),
              COALESCE(SUM(json_extract(data,'$.suppressed')),0) FROM bridge_events
              WHERE kind IN ('action_proposed','experience_injected') AND json_extract(data,'$.retrieved') IS NOT NULL",[],
            |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
        let reason:Option<String>=self.connection.query_row(
            "SELECT json_extract(data,'$.episode.reason') FROM learning_episodes ORDER BY sequence DESC LIMIT 1",
            [],|r|r.get(0)).optional()?.flatten();
        let reason: Option<crate::episode::Reason> =
            reason.and_then(|s| serde_json::from_value(json!(s)).ok());
        Ok(
            json!({"mode":self.learning_mode()?,"sessions":count("SELECT COUNT(*) FROM bridge_sessions")?,
            "events":count("SELECT COUNT(*) FROM bridge_events")?,"episodes":count("SELECT COUNT(*) FROM learning_episodes")?,
            "patterns":inbox["patterns"],"review_items":inbox["items"].as_array().map_or(0,Vec::len),
            "observed_failures":count("SELECT COUNT(*) FROM experiences e JOIN bridge_runs r ON r.experience_id=e.id WHERE json_extract(e.data,'$.outcome')='failure' AND json_extract(e.data,'$.evaluation.status')='completed'")?,
            "candidate_corrections":count("SELECT COUNT(*) FROM lessons WHERE json_extract(data,'$.status')='candidate' AND json_extract(data,'$.trigger.kind')='correction'")?,
            "last_episode_reason":reason,"retrieved":retrieved,"advice_deliveries":advice_deliveries,"duplicates_suppressed":suppressed,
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
        markers.insert(name.to_owned(), blake3::hash(&bytes).to_hex().to_string());
    }
    // Pin directly named local scripts (including interpreter arguments)
    // without evaluating shell expansions or following repository symlinks.
    let mut programs = BTreeMap::new();
    for check in checks {
        let words = shell_words::split(check)
            .map_err(|_| Error::InvalidInput("Cannot review malformed check".into()))?;
        for (i, word) in words.iter().enumerate() {
            let path = word.strip_prefix("./").unwrap_or(word);
            let interpreter = matches!(
                words[0].as_str(),
                "sh" | "bash" | "python" | "python3" | "node" | "ruby"
            );
            if crate::reflection::correction::relative_file(path)
                && ((i == 0 && word.contains('/'))
                    || (i == 1 && interpreter && !word.starts_with('-')))
            {
                let bytes =
                    crate::episode::bounded_file(root, path, 1024 * 1024).ok_or_else(|| {
                        Error::Intervention(
                            "Check input missing, too large or not a regular local file".into(),
                        )
                    })?;
                markers.insert(path.to_owned(), blake3::hash(&bytes).to_hex().to_string());
            }
            if i == 0
                && !word.contains('/')
                && let Some(executable) = crate::integrations::install::find_executable(word)
            {
                let file = executable.canonicalize()?;
                let metadata = file.metadata()?;
                if !metadata.is_file() || metadata.len() > 128 * 1024 * 1024 {
                    return Err(Error::Intervention(
                        "Cannot fingerprint evaluator tool".into(),
                    ));
                }
                programs.insert(
                    word.clone(),
                    digest(&(file.clone(), crate::store::artifact(&file)?.blake3))?,
                );
            }
        }
    }
    let shell = crate::store::artifact(Path::new("/bin/sh"))?;
    Ok(
        json!({"schema":2,"root":root,"commit":head,"configuration":markers,"checks":checks,
            "native_checkpoint":checks.last(),"max_native_checkpoints":crate::episode::MAX_ATTEMPTS,
            "programs":programs,"search_path_digest":digest(&std::env::var_os("PATH"))?,
        "timeout_seconds":timeout,"shell":shell.blake3,"environment":"inherited","workspace":"live checkout",
        "warning":"Checks run in the live checkout at run completion and after the final listed check in native sessions. Review all project code they invoke."}),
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
