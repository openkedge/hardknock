// SPDX-License-Identifier: Apache-2.0
//! Checkout-local approvals. Never insert remote assertions into lessons or trials.
use super::{LearningMode, Store, bindings::origin};
use crate::{
    Result,
    bridge::{config::Config, recording::git},
    core::{EnvironmentMode, LessonId, StateRef},
    episode::team_document,
    experience::ExperienceContext,
    portable::{Category, Document, Observation, facts, hash, invalid},
    reflection::correction::relative_file,
    retrieval::QueryContext,
};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Approval {
    root: PathBuf,
    repository: String,
    commit: String,
    origin_digest: String,
    file: String,
    file_digest: String,
    document: Document,
    bound: bool,
    revoked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Feedback {
    outcome: Observation,
    local_lesson: Option<LessonId>,
    local_revision: Option<u32>,
    provenance: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Tier {
    ImportedAdvisory,
    LocallyApplicableAdvisory,
    LocallyReplaySupported,
    Contradicted,
    Stale,
    Revoked,
}

#[derive(Clone, Debug, Serialize)]
pub struct Advisory {
    pub id: String,
    pub revision: u32,
    pub digest: String,
    pub recommendation: String,
    tier: Tier,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Contribution {
    schema: String,
    id: String,
    revision: u32,
    document_digest: String,
    outcome: Observation,
    source: String,
}
impl Contribution {
    fn new(document: &Document, outcome: Observation, source: String) -> Self {
        Self {
            schema: "hardknock.team-observation/v1".into(),
            id: document.lesson.id.clone(),
            revision: document.lesson.revision,
            document_digest: document.digest.clone(),
            outcome,
            source,
        }
    }
}

fn load(root: &Path, file: &str) -> Result<(Document, String)> {
    let bytes = team_document(root, file)
        .ok_or_else(|| invalid("Expected a regular, bounded .json file in .hardknock/lessons"))?;
    let document: Document = serde_json::from_slice(&bytes)
        .map_err(|_| invalid("Malformed team lesson or unsupported schema"))?;
    document.check()?;
    Ok((document, blake3::hash(&bytes).to_hex().to_string()))
}

impl Approval {
    fn tier(
        &self,
        store: &Store,
        ctx: &ExperienceContext,
        remote: Option<&str>,
        feedback: &[Feedback],
    ) -> Tier {
        if self.revoked {
            return Tier::Revoked;
        }
        let doc = &self.document;
        if feedback
            .iter()
            .any(|f| f.outcome == Observation::Contradicted)
        {
            return Tier::Contradicted;
        }
        if self.root != ctx.repository.path
            || self.commit != ctx.repository.commit
            || remote != Some(&self.origin_digest)
            || doc.check().is_err()
            || !team_document(&self.root, &self.file)
                .is_some_and(|b| blake3::hash(&b).to_hex().as_str() == self.file_digest)
            || feedback.iter().any(|f| {
                matches!(
                    f.outcome,
                    Observation::NoLongerApplicable | Observation::NeedsNarrowing
                )
            })
        {
            return Tier::Stale;
        }
        if !self.bound {
            return Tier::ImportedAdvisory;
        }
        if !self.applicable(ctx) {
            return Tier::Stale;
        }
        for f in feedback {
            if let Some(id) = &f.local_lesson {
                if local_support(store, self, id).is_ok_and(|checked| {
                    checked.local_revision == f.local_revision && checked.provenance == f.provenance
                }) {
                    return Tier::LocallyReplaySupported;
                }
                return Tier::Stale;
            }
        }
        Tier::LocallyApplicableAdvisory
    }

    fn applicable(&self, ctx: &ExperienceContext) -> bool {
        ctx.environment.cwd == self.root
            && facts(ctx).is_ok_and(|f| {
                f == self
                    .document
                    .lesson
                    .required_facts
                    .platform_shell_and_markers
            })
            && self.document.lesson.applicability.local_facts(&self.root)
    }
}

fn local_support(store: &Store, a: &Approval, id: &LessonId) -> Result<Feedback> {
    let lesson = store.lesson(id)?;
    let source = store.experience(&lesson.source_experience)?;
    let projected = Document::project(store, id, true)?;
    if projected.lesson.id == a.document.lesson.id
        || source.starting_state.repo_path != a.root
        || source.starting_state.git_commit != a.commit
        || projected.lesson.applicability != a.document.lesson.applicability
        || projected.lesson.required_facts != a.document.lesson.required_facts
    {
        return Err(invalid(
            "Expected an independent local replay of the same correction in the approved snapshot",
        ));
    }
    Ok(Feedback {
        outcome: Observation::IndependentlySupported,
        local_lesson: Some(id.clone()),
        local_revision: Some(lesson.version),
        provenance: hash(&("local-source", lesson.source_experience))?,
    })
}

impl Store {
    fn approvals(&self, root: &Path) -> Result<Vec<Approval>> {
        let mut stmt = self
            .connection
            .prepare("SELECT data FROM portable_lessons WHERE root=?1 ORDER BY logical_id")?;
        let rows = stmt.query_map([root.to_string_lossy()], |r| r.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }
    fn approval(&self, root: &Path, id: &str) -> Result<Option<Approval>> {
        let data: Option<String> = self
            .connection
            .query_row(
                "SELECT data FROM portable_lessons WHERE root=?1 AND logical_id=?2",
                params![root.to_string_lossy(), id],
                |r| r.get(0),
            )
            .optional()?;
        data.map(|s| Ok(serde_json::from_str(&s)?)).transpose()
    }
    fn save_approval(&self, a: &Approval) -> Result<()> {
        self.connection.execute(
            "INSERT INTO portable_lessons(root,logical_id,data) VALUES(?1,?2,?3)
            ON CONFLICT(root,logical_id) DO UPDATE SET data=excluded.data",
            params![
                a.root.to_string_lossy(),
                a.document.lesson.id,
                serde_json::to_string(a)?
            ],
        )?;
        Ok(())
    }
    fn observations(&self, a: &Approval) -> Result<Vec<Feedback>> {
        let mut stmt=self.connection.prepare("SELECT data FROM portable_feedback WHERE root=?1 AND logical_id=?2 AND digest=?3 ORDER BY observation,provenance")?;
        let rows = stmt.query_map(
            params![
                a.root.to_string_lossy(),
                a.document.lesson.id,
                a.document.digest
            ],
            |r| r.get::<_, String>(0),
        )?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }

    pub(crate) fn inspect_team_document(&self, root: &Path, file: &str) -> Result<Value> {
        let (doc, bytes) = load(root, file)?;
        let prior = self.approval(root, &doc.lesson.id)?;
        Ok(
            json!({"document":doc,"file_digest":bytes,"origin_digest":origin(root),
            "prior_approval":prior,"authority":"none"}),
        )
    }

    pub(crate) fn review_import(
        &self,
        state: &StateRef,
        request: &crate::portable::ImportRequest,
        approve: Option<&str>,
    ) -> Result<Value> {
        let root = &state.repo_path;
        let crate::portable::ImportRequest {
            file,
            repository,
            category,
            source,
        } = request;
        if !relative_file(repository) || repository.contains('/') || repository.len() > 64 {
            return Err(invalid("Choose a simple private repository label"));
        }
        let (document, file_digest) = load(root, file)?;
        let remote = origin(root).ok_or_else(|| invalid("Origin unavailable"))?;
        if source.as_ref().is_some_and(|s| *s != remote)
            || document.lesson.applicability.category() != *category
        {
            return Err(invalid(
                "Expected source or permitted category does not match",
            ));
        }
        if git(
            root,
            &[
                "--no-replace-objects",
                "rev-parse",
                "--verify",
                &format!("{}:.hardknock/lessons/{file}", state.git_commit),
            ],
        )
        .is_none()
        {
            return Err(invalid("Review a committed team lesson"));
        }
        let tx = self.connection.unchecked_transaction()?;
        let prior = self.approval(root, &document.lesson.id)?;
        for other in self.approvals(root)? {
            if other.repository != *repository
                || (other.file == *file
                    && other.document.lesson.id != document.lesson.id
                    && !other.revoked)
            {
                return Err(invalid(
                    "Repository label changed or path already bound to a different lesson",
                ));
            }
        }
        if let Some(old) = &prior {
            let old_l = &old.document.lesson;
            if old_l.revision > document.lesson.revision
                || (old_l.revision == document.lesson.revision
                    && (old.document.digest != document.digest || old.revoked))
                || old_l.applicability.category() != *category
            {
                return Err(invalid(
                    "Rolled back, conflicting, revoked or reclassified lesson revision",
                ));
            }
        }
        let mut next = Approval {
            bound: false,
            root: root.clone(),
            repository: repository.clone(),
            commit: state.git_commit.clone(),
            origin_digest: remote,
            file: file.clone(),
            file_digest,
            document,
            revoked: false,
        };
        let context = ExperienceContext::capture(state, root, EnvironmentMode::Controlled)?;
        next.bound = next.applicable(&context);
        let feedback = self.observations(&next)?;
        let tier = next.tier(self, &context, Some(&next.origin_digest), &feedback);
        let plan = json!({"previous":prior,"proposed":next,"tier":tier,"authority":"advisory_only",
            "execution":false,"permitted_category":category,"required_source":source,"observations":feedback});
        let token = hash(&("team-import/v2", &self.home, &plan))?;
        if let Some(approved) = approve {
            if approved != token {
                return Err(invalid(
                    "Plan changed. Review the current team lesson and checkout again",
                ));
            }
            self.save_approval(&next)?;
        }
        tx.commit()?;
        Ok(json!({"plan":plan,"approval_digest":token,"imported":approve.is_some()}))
    }

    pub(crate) fn team_list(&self, ctx: &ExperienceContext) -> Result<Value> {
        let root = &ctx.repository.path;
        let mut items = vec![];
        let remote = origin(root);
        for a in self.approvals(root)? {
            let feedback = self.observations(&a)?;
            items.push(
                json!({"id":a.document.lesson.id,"revision":a.document.lesson.revision,
                "file":a.file,"digest":a.document.digest,"repository":a.repository,
                "tier":a.tier(self,ctx,remote.as_deref(),&feedback),"observations":feedback}),
            );
        }
        Ok(json!({"imports":items}))
    }

    pub(crate) fn revoke_team(&self, root: &Path, id: &str) -> Result<Value> {
        let tx = self.connection.unchecked_transaction()?;
        let mut a = self
            .approval(root, id)?
            .ok_or_else(|| invalid("Unknown team lesson in this checkout"))?;
        a.revoked = true;
        self.save_approval(&a)?;
        tx.commit()?;
        Ok(json!({"id":id,"revision":a.document.lesson.revision,"tier":Tier::Revoked}))
    }

    pub(crate) fn team_feedback(
        &self,
        ctx: &ExperienceContext,
        id: &str,
        outcome: Observation,
        local: Option<&LessonId>,
    ) -> Result<Value> {
        let root = &ctx.repository.path;
        let tx = self.connection.unchecked_transaction()?;
        let a = self
            .approval(root, id)?
            .ok_or_else(|| invalid("Unknown team lesson in this checkout"))?;
        let f = match (outcome, local) {
            (Observation::IndependentlySupported, Some(lesson))
                if matches!(
                    a.tier(self, ctx, origin(root).as_deref(), &self.observations(&a)?),
                    Tier::LocallyApplicableAdvisory | Tier::LocallyReplaySupported
                ) =>
            {
                local_support(self, &a, lesson)?
            }
            (Observation::IndependentlySupported, _) | (_, Some(_)) => {
                return Err(invalid(
                    "Only independent support requires an applicable lesson and --lesson with a matching local replay",
                ));
            }
            (_, None) => Feedback {
                outcome,
                local_lesson: None,
                local_revision: None,
                provenance: hash(&("review", id, &a.document.digest))?,
            },
        };
        let inserted=self.connection.execute("INSERT OR IGNORE INTO portable_feedback(root,logical_id,digest,observation,provenance,data) VALUES(?1,?2,?3,?4,?5,?6)",
            params![root.to_string_lossy(),id,a.document.digest,serde_json::to_string(&outcome)?,f.provenance,serde_json::to_string(&f)?])?;
        tx.commit()?;
        Ok(
            json!({"recorded":inserted==1,"contribution":Contribution::new(&a.document,outcome,f.provenance)}),
        )
    }

    pub(crate) fn team_observations(
        &self,
        root: &Path,
        file: &str,
        reports: &[String],
    ) -> Result<Value> {
        let (document, _) = load(root, file)?;
        let mut items = Vec::new();
        for name in reports {
            let bytes = team_document(root, name)
                .ok_or_else(|| invalid("Missing or unsafe observation file"))?;
            let item: Contribution = serde_json::from_slice(&bytes)
                .map_err(|_| invalid("Malformed team observation"))?;
            if !crate::portable::valid_hash(&item.source)
                || item != Contribution::new(&document, item.outcome, item.source.clone())
            {
                return Err(invalid(
                    "Observation must refer to this exact team document",
                ));
            }
            if !items.contains(&item) {
                items.push(item);
            }
        }
        Ok(
            json!({"untrusted_reports":items,"duplicates":reports.len()-items.len(),"local_evidence_added":0}),
        )
    }

    pub(crate) fn team_advisory(&self, q: &QueryContext, local: bool) -> Result<Option<Advisory>> {
        if local || q.proposed_actions.len() != 1 || q.repository.path != q.environment.cwd {
            return Ok(None);
        }
        let approvals = self.approvals(&q.repository.path)?;
        if approvals.is_empty() || self.learning_mode()? != LearningMode::Verified {
            return Ok(None);
        }
        let config = Config::load(&self.home)?;
        if config.development.max_lessons == 0 {
            return Ok(None);
        }
        let cfg = config.bridge;
        let remote = origin(&q.repository.path);
        // An intercepted action can follow an old session context. Never rely
        // on that snapshot alone for a mutable Git approval.
        if git(&q.repository.path, &["rev-parse", "HEAD^{commit}"]).as_ref()
            != Some(&q.repository.commit)
        {
            return Ok(None);
        }
        let state = StateRef {
            repo_path: q.repository.path.clone(),
            git_commit: q.repository.commit.clone(),
            tree_hash: String::new(),
        };
        let context =
            ExperienceContext::capture(&state, &state.repo_path, EnvironmentMode::Inherited)?;
        // A conflicting, quarantined or contradicted local correction may
        // have been removed by ranking. Never fill the resulting vacancy
        // with a weaker team claim for that same operation.
        if self.all_lessons()?.iter().any(|l| {
            l.status != crate::lesson::LessonStatus::Candidate
                && l.context_match.matches(&context)
                && crate::applicability::signal(l, q).is_some()
        }) {
            return Ok(None);
        }
        let mut advice: Option<Advisory> = None;
        for a in approvals {
            let l = &a.document.lesson;
            if !l.applicability.matches(q) || !l.applicability.allowed(&cfg.policy) {
                continue;
            }
            let tier = a.tier(self, &context, remote.as_deref(), &self.observations(&a)?);
            if !matches!(
                tier,
                Tier::LocallyApplicableAdvisory | Tier::LocallyReplaySupported
            ) {
                continue;
            }
            if let Some(existing) = &advice {
                if existing.recommendation != l.recommendation
                    || l.applicability.category() == Category::GeneratedFile
                {
                    return Ok(None);
                }
                continue;
            }
            advice = Some(Advisory {
                id: l.id.clone(),
                revision: l.revision,
                digest: a.document.digest.clone(),
                recommendation: l.recommendation.clone(),
                tier,
            });
        }
        Ok(advice.filter(|item| {
            cfg.max_context_lessons > 0
                && serde_json::to_vec(item).is_ok_and(|b| b.len() <= cfg.max_context_bytes)
        }))
    }
}
