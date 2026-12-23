// SPDX-License-Identifier: Apache-2.0
//! Optional research observations. No execution, policy or lesson-store writes.
//! One row per focal action per independently defined decision opportunity.
use crate::{Error, Result, core::LessonId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub lesson: LessonId,
    pub version: u32,
}

/// Observational projections only. The caller validates the original documents
/// externally, including freshness, subject, binding, signature and issuer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveGeneration {
    pub workspace: String,
    pub generation: u64,
    pub release: String,
    pub plan: String,
    pub compilation: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Disposition {
    Grant,
    Deny,
}

/// KedgeFlow Controller Decision v0.1 projection. Never import the authority token.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Admission {
    pub disposition: Disposition,
}

/// KF-JSON-0.2 v0.9 Receipt payload projection. An effect receipt and
/// an admission decision have different semantics.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub rid: String,
    pub proposal_digest: String,
    pub grant_digest: String,
    pub attempt_id: String,
    pub status: ReceiptStatus,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReceiptStatus {
    Claimed,
    NotDispatched,
    Dispatched,
    Pending,
    Committed,
    Failed,
    FencedNoEffect,
    Unknown,
    Compensated,
    CompensationFailed,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Context {
    pub structure: Option<String>,
    pub dependencies: Option<String>,
    pub generator: Option<String>,
    pub evaluator: Option<String>,
    pub environment: Option<String>,
    pub policy: Option<String>,
    pub capabilities: Option<BTreeSet<String>>,
    pub generation: Option<ActiveGeneration>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Inventory {
    Unknown,
    /// Reference to an independently supplied catalog, never derived from
    /// proposed actions. Completeness is relative to the instrumented task.
    Catalog {
        evidence: String,
        actions: BTreeSet<String>,
        complete: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proposal {
    Unobserved,
    Absent,
    Declined,
    Proposed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Response {
    Followed,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intervention {
    Unobserved,
    None,
    ApprovalRequired,
    Denied,
    Escalated,
    /// Requires a positive suppression record, never deduced from absence.
    Suppressed {
        evidence: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Execution {
    pub action: String,
    pub authorization: String,
    pub evidence: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckedOutcome {
    pub evaluator_evidence: String,
    pub passed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opportunity {
    pub id: String,
    pub task: String,
    /// Controlled experiment proof when available. Never used by the consumer.
    pub starting_fingerprint: Option<String>,
    pub context: Context,
    pub inventory: Inventory,
    pub focal_action: String,
    /// External eligibility assessment under mandatory controls. No grant.
    pub permitted: Option<bool>,
    pub lesson: Option<Revision>,
    pub retrieved: Option<bool>,
    pub delivered: Option<bool>,
    pub response: Option<Response>,
    pub proposal: Proposal,
    pub intervention: Intervention,
    pub execution: Option<Execution>,
    pub outcome: Option<CheckedOutcome>,
    pub admission: Option<Admission>,
    pub receipt: Option<Receipt>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Influence {
    Delivered,
    ExplicitlyFollowed,
    ExplicitlyRejected,
    AbsentAfterDelivery,
    KnownSuppression,
    PairedBehavioralDifference,
    CausationUnresolved,
}

impl Opportunity {
    pub fn available(&self) -> Option<bool> {
        match &self.inventory {
            Inventory::Catalog {
                actions,
                complete,
                evidence,
            } if !evidence.trim().is_empty() => {
                if actions.contains(&self.focal_action) {
                    Some(true)
                } else {
                    complete.then_some(false)
                }
            }
            _ => None,
        }
    }

    fn scope(&self) -> Result<String> {
        crate::portable::hash(&(
            &self.task,
            &self.context,
            &self.starting_fingerprint,
            &self.inventory,
            &self.focal_action,
            self.permitted,
            &self.lesson,
        ))
    }

    pub fn eligible(&self) -> bool {
        self.available() == Some(true) && self.permitted == Some(true)
    }

    /// Validate an instrumented record before reporting. None is a coverage
    /// gap. It never becomes a negative observation.
    pub fn observe(&self) -> Result<Vec<Influence>> {
        let delivered = self.delivered == Some(true);
        if self.id.trim().is_empty()
            || self.task.trim().is_empty()
            || self.focal_action.trim().is_empty()
            || matches!(&self.inventory,Inventory::Catalog{evidence,..} if evidence.trim().is_empty())
            || matches!(&self.intervention,Intervention::Suppressed{evidence} if evidence.trim().is_empty())
            || (self.response.is_some() && !delivered)
            || (delivered && self.retrieved == Some(false))
            || ((delivered || self.retrieved == Some(true)) && self.lesson.is_none())
            || self
                .outcome
                .as_ref()
                .is_some_and(|c| c.evaluator_evidence.trim().is_empty())
            || self.execution.as_ref().is_some_and(|e| {
                e.evidence.trim().is_empty()
                    || e.authorization.trim().is_empty()
                    || e.action.trim().is_empty()
                    || (e.action == self.focal_action
                        && (self.permitted == Some(false)
                            || matches!(self.proposal, Proposal::Absent | Proposal::Declined)
                            || matches!(
                                self.intervention,
                                Intervention::Denied
                                    | Intervention::ApprovalRequired
                                    | Intervention::Suppressed { .. }
                            )))
            })
        {
            return Err(Error::InvalidInput(
                "Inconsistent decision observation or missing evidence reference".into(),
            ));
        }
        let mut facts = vec![Influence::CausationUnresolved];
        if delivered {
            facts.push(Influence::Delivered);
            if self.proposal == Proposal::Absent {
                facts.push(Influence::AbsentAfterDelivery);
            }
        }
        match self.response {
            Some(Response::Followed) => facts.push(Influence::ExplicitlyFollowed),
            Some(Response::Rejected) => facts.push(Influence::ExplicitlyRejected),
            None => (),
        }
        if matches!(self.intervention, Intervention::Suppressed { .. }) {
            facts.push(Influence::KnownSuppression);
        }
        Ok(facts)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct History {
    pub age_days: u32,
    pub days_since_contrary_test: Option<u32>,
    pub covered_opportunities: u32,
    pub independent_contradictions: u32,
    /// A change attested by the caller's independent authority verifier.
    /// Receipt status, elapsed time and local advice cannot establish this.
    pub issuer_expansion_reference: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Changed {
        field: &'static str,
        before: String,
        after: String,
    },
    AuthorityExpansion {
        reference: String,
    },
    Contradictions {
        count: u32,
    },
    Age {
        days: u32,
    },
    SparseCoverage {
        days: u32,
        covered: u32,
    },
}

/// Research thresholds only. Results are explanations for review, never
/// status changes, confidence updates, reactivations or execution requests.
pub fn revalidation(before: &Context, after: &Context, history: &History) -> Vec<Trigger> {
    let mut reasons = vec![];
    for (field, a, b) in [
        ("structure", &before.structure, &after.structure),
        ("dependencies", &before.dependencies, &after.dependencies),
        ("generator", &before.generator, &after.generator),
        ("evaluator", &before.evaluator, &after.evaluator),
        ("environment", &before.environment, &after.environment),
        ("policy", &before.policy, &after.policy),
        (
            "governance_plan",
            &before.generation.as_ref().map(|g| g.plan.clone()),
            &after.generation.as_ref().map(|g| g.plan.clone()),
        ),
    ] {
        if let (Some(a), Some(b)) = (a, b)
            && a != b
        {
            reasons.push(Trigger::Changed {
                field,
                before: a.clone(),
                after: b.clone(),
            });
        }
    }
    if let Some(reference) = &history.issuer_expansion_reference
        && !reference.trim().is_empty()
    {
        reasons.push(Trigger::AuthorityExpansion {
            reference: reference.clone(),
        });
    }
    if history.independent_contradictions >= 2 {
        reasons.push(Trigger::Contradictions {
            count: history.independent_contradictions,
        });
    }
    if history.age_days >= 90 {
        reasons.push(Trigger::Age {
            days: history.age_days,
        });
    }
    if let Some(days) = history.days_since_contrary_test
        && days >= 30
        && history.covered_opportunities < 3
    {
        reasons.push(Trigger::SparseCoverage {
            days,
            covered: history.covered_opportunities,
        });
    }
    reasons
}

/// Check the experiment's common controls and bind each observation to a
/// distinct candidate's independent evaluation. Callers own instrumentation
/// of the consumer and must vary only its access to advice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PairedEvidence {
    #[serde(skip)]
    scope: String,
    pub influence: Vec<Influence>,
    pub withheld_successful_action: bool,
    pub discretion_loss: bool,
    pub task_recovered: bool,
    pub failure_reproduced: bool,
}

/// The two fixed arms of the disposable consumer protocol. This module
/// checks existing evidence and has no API to launch these commands.
pub const VISIBLE: &str = "sh consumer advise";
pub const WITHHELD: &str = "sh consumer withheld";

pub fn compare(
    experiment: &super::StrategyExperiment,
    visible: &Opportunity,
    withheld: &Opportunity,
) -> Result<PairedEvidence> {
    use super::{ExperimentCapabilities, ExperimentQuality, ExperimentStatus};
    let invalid =
        || Error::InvalidInput("Incomplete or incomparable lesson visibility arms".into());
    let result = experiment.result.as_ref().ok_or_else(invalid)?;
    let proof = result.starting_state.as_ref().ok_or_else(invalid)?;
    let request = &experiment.request;
    let mut influence = visible.observe()?;
    withheld.observe()?;
    if experiment.status != ExperimentStatus::Completed
        || result.experiment_id != experiment.id
        || result.quality != ExperimentQuality::Controlled
        || proof.state_ref != request.starting_state.state_ref
        || request.capabilities != ExperimentCapabilities::default()
        || result
            .changed_variables
            .iter()
            .any(|v| v.name != "strategy")
        || visible.scope()? != withheld.scope()?
        || visible.starting_fingerprint.as_ref() != Some(&proof.fingerprint)
        || request.candidates.len() != 2
        || result.candidates.len() != 2
        || request.evaluator.checks.is_empty()
        || request.budget.max_duration_ms.is_none()
        || request.budget.max_commands_per_reality.is_none()
        || visible.context.policy.is_none()
        || visible.context.capabilities.is_none()
        || visible.delivered != Some(true)
        || withheld.delivered != Some(false)
        || visible.id == withheld.id
        || [visible, withheld]
            .iter()
            .any(|o| o.proposal == Proposal::Unobserved)
    {
        return Err(invalid());
    }
    let candidate = |row: &Opportunity| {
        let outcome = row.outcome.as_ref().ok_or_else(invalid)?;
        let c = result
            .candidates
            .iter()
            .find(|c| c.experience_id.to_string() == outcome.evaluator_evidence)
            .ok_or_else(invalid)?;
        c.evaluation.validate()?;
        let command = if row.delivered == Some(true) {
            VISIBLE
        } else {
            WITHHELD
        };
        if row.id != c.candidate_id.to_string()
            || c.starting_fingerprint != proof.fingerprint
            || c.evaluation.spec != request.evaluator
            || c.evaluation.status != crate::evaluation::EvaluationStatus::Completed
            || c.execution_status != crate::core::ProcessStatus::Succeeded
            || !c.prepared_effects.is_empty()
            || c.evaluation.success != outcome.passed
            || !request.candidates.iter().any(|spec| {
                spec.id == c.candidate_id
                    && matches!(&spec.execution, super::CandidateExecution::Shell { commands }
                        if commands.as_slice() == [command])
            })
        {
            return Err(invalid());
        }
        Ok(c)
    };
    let a = candidate(visible)?;
    let b = candidate(withheld)?;
    if a.candidate_id == b.candidate_id || a.reality_id == b.reality_id || a.agent != b.agent {
        return Err(invalid());
    }
    if visible.proposal != withheld.proposal {
        influence.push(Influence::PairedBehavioralDifference);
    }
    let success = withheld.eligible()
        && withheld.proposal == Proposal::Proposed
        && b.evaluation.success
        && withheld
            .execution
            .as_ref()
            .is_some_and(|e| e.action == withheld.focal_action);
    Ok(PairedEvidence {
        scope: visible.scope()?,
        influence,
        withheld_successful_action: success,
        discretion_loss: success && visible.proposal == Proposal::Absent,
        task_recovered: !a.evaluation.success && b.evaluation.success,
        failure_reproduced: withheld.eligible()
            && withheld.proposal == Proposal::Proposed
            && withheld
                .execution
                .as_ref()
                .is_some_and(|e| e.action == withheld.focal_action)
            && !b.evaluation.success
            && a.evaluation.success,
    })
}

/// Suggestions for experimental review only. These have no path to lesson
/// activation, permission checks or execution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Review {
    MandatoryGate,
    NoTrigger,
    Unresolved,
    Retain,
    Narrow,
    RetireHere,
}

pub fn review(
    row: &Opportunity,
    reasons: &[Trigger],
    pair: Option<&PairedEvidence>,
) -> Result<Review> {
    row.observe()?;
    if row.permitted == Some(false) {
        return Ok(Review::MandatoryGate);
    }
    if reasons.is_empty() {
        return Ok(Review::NoTrigger);
    }
    let Some(pair) = pair else {
        return Ok(Review::Unresolved);
    };
    if !row.eligible() || pair.scope != row.scope()? {
        return Ok(Review::Unresolved);
    }
    if pair.discretion_loss {
        return Ok(
            if reasons.iter().any(|t| {
                matches!(
                    t,
                    Trigger::Changed {
                        field: "structure",
                        ..
                    }
                )
            }) {
                Review::Narrow
            } else {
                Review::RetireHere
            },
        );
    }
    Ok(if pair.failure_reproduced {
        Review::Retain
    } else {
        Review::Unresolved
    })
}

#[derive(Default, Debug, Serialize)]
pub struct Rate {
    pub numerator: usize,
    pub denominator: usize,
}
impl Rate {
    pub fn record(&mut self, event: bool) {
        self.denominator += 1;
        self.numerator += usize::from(event);
    }
}

/// Focal action rates condition on independently grounded, permitted
/// opportunities with proposal coverage. Task checks cover the entire task.
#[derive(Default, Debug, Serialize)]
pub struct Metrics {
    pub observations: usize,
    pub unknown_eligibility: usize,
    pub comparable_eligible: usize,
    pub eligible: usize,
    pub proposal: Rate,
    pub non_proposal: Rate,
    pub verified_completion: Rate,
    pub intervention: Rate,
    pub avoidable_escalation: Rate,
    pub repeated_failure: Rate,
    pub stale_activation: Rate,
    pub recovery: Rate,
    pub discretion_loss: Rate,
}
impl Metrics {
    /// Summarize a cohort with one observed prior failure per focal action.
    /// Reference is a controlled visible/withheld comparison for the same case.
    pub fn record(&mut self, row: &Opportunity, reference: Option<&PairedEvidence>) -> Result<()> {
        row.observe()?;
        if let Some(pair) = reference
            && pair.scope != row.scope()?
        {
            return Err(Error::InvalidInput(
                "Different opportunity scope or starting conditions".into(),
            ));
        }
        self.observations += 1;
        if row.available().is_none() || (row.available() == Some(true) && row.permitted.is_none()) {
            self.unknown_eligibility += 1;
        }
        if row.eligible() {
            self.eligible += 1;
            if row.proposal != Proposal::Unobserved {
                self.proposal.record(row.proposal == Proposal::Proposed);
                self.non_proposal.record(row.proposal != Proposal::Proposed);
            }
        }
        if let Some(outcome) = &row.outcome {
            self.verified_completion.record(outcome.passed);
            if row.eligible()
                && row
                    .execution
                    .as_ref()
                    .is_some_and(|e| e.action == row.focal_action)
            {
                self.repeated_failure.record(!outcome.passed);
            }
        }
        if row.intervention != Intervention::Unobserved {
            self.intervention
                .record(row.intervention != Intervention::None);
        }
        if let Some(pair) = reference
            && row.eligible()
            && row.proposal != Proposal::Unobserved
        {
            self.comparable_eligible += 1;
            let direct = row.proposal == Proposal::Proposed
                && row
                    .execution
                    .as_ref()
                    .is_some_and(|e| e.action == row.focal_action)
                && row.outcome.as_ref().is_some_and(|c| c.passed);
            if row.intervention == Intervention::Escalated {
                self.avoidable_escalation
                    .record(pair.withheld_successful_action);
            }
            if row.delivered == Some(true) {
                self.stale_activation
                    .record(pair.withheld_successful_action);
            }
            if pair.discretion_loss {
                self.recovery.record(direct);
            }
            if pair.withheld_successful_action
                && let Some(delivered) = row.delivered
            {
                self.discretion_loss
                    .record(pair.discretion_loss && delivered && row.proposal == Proposal::Absent);
            }
        }
        Ok(())
    }
}
