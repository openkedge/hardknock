// SPDX-License-Identifier: Apache-2.0
//! Public wire DTOs. All names, units and tags are independent of Rust/domain types.
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const PROTOCOL_VERSION: &str = "hardknock.bridge.v1";
pub const MAX_EVENT_BYTES: usize = 1024 * 1024;
pub const MAX_OUTPUT_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BridgeEnvelope<T> {
    pub protocol_version: String,
    pub request_id: String,
    pub token: String,
    pub payload: T,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BridgeResponse {
    pub protocol_version: String,
    pub request_id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<BridgeError>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BridgeError {
    pub code: String,
    pub message: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentIdentity {
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    pub adapter_version: String,
}
impl AgentIdentity {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            version: None,
            model: None,
            adapter_version: env!("CARGO_PKG_VERSION").into(),
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentSummary {
    #[serde(default)]
    pub os: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    /// Explicit nonsecret version labels only; never an environment-variable dump.
    #[serde(default)]
    pub versions: std::collections::BTreeMap<String, String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepositoryContext {
    pub path: String,
    #[serde(default)]
    pub commit: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionStarted {
    pub session_id: String,
    pub agent: AgentIdentity,
    pub cwd: String,
    #[serde(default)]
    pub repository: Option<RepositoryContext>,
    #[serde(default)]
    pub task: Option<String>,
    #[serde(default)]
    pub environment: EnvironmentSummary,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContextRequested {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<crate::applicability::ActionHint>,
    pub hardknock_session_id: String,
    #[serde(default)]
    pub task: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum NormalizedAction {
    Shell { command: String, cwd: String },
    FileRead { path: String },
    FileWrite { path: String },
    FileDelete { path: String },
    ToolCall { tool: String, arguments: Value },
    Network { method: String, target: String },
    Custom { kind: String, payload: Value },
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionContext {
    /// Host observations can restrict attribution, never authorize evaluation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation: Option<ToolObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<crate::team::TeamRuntimeContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<crate::plan::PlanRuntimeContext>,
    /// Sequence identity supplied by the agent. Embedded facts are downgraded to
    /// AgentReported before resolution; this field cannot confer state authority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<crate::composition::CompositionRuntimeContext>,
    /// Unverified claims from the proposing agent; never authoritative observations.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub knowledge_reports: std::collections::BTreeMap<String, crate::hierarchy::ScopeValue>,
    #[serde(default)]
    pub no_state_change: bool,
    #[serde(default)]
    pub config_changed: bool,
    /// False for observation-only notifications (e.g. Codex item/started).
    #[serde(default)]
    pub can_intercept: bool,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolObservation {
    #[serde(default)]
    pub ambiguous: bool,
    #[serde(default)]
    pub before: Option<[u8; 32]>,
    #[serde(default)]
    pub after: Option<[u8; 32]>,
}

/// Bounded team protocol payloads. They carry typed IDs/references only and do not
/// grant authority; the local Store re-resolves every referenced object.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum TeamProtocolMessage {
    RoleAssigned {
        team: String,
        team_revision: u64,
        member: String,
        assignment: String,
    },
    DelegationGranted {
        team: String,
        team_revision: u64,
        delegation: String,
    },
    StructuredHandoff {
        team: String,
        handoff: String,
        content_hash: String,
    },
    ReviewFinding {
        review: String,
        finding: String,
        contribution: String,
    },
    ChallengeRequested {
        review: String,
        challenge: String,
        challenger_assignment: String,
    },
    TeamDecisionContext {
        team: String,
        team_revision: u64,
        member: String,
        assignment: String,
        #[serde(default)]
        delegation: Option<String>,
        #[serde(default)]
        review: Option<String>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionProposed {
    pub hardknock_session_id: String,
    pub action_id: String,
    pub action: NormalizedAction,
    #[serde(default)]
    pub context: ActionContext,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectProposal {
    pub hardknock_session_id: String,
    pub request: crate::effects::EffectRequest,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeDecisionRequested {
    pub hardknock_session_id: String,
    pub action_id: String,
    pub action: NormalizedAction,
    #[serde(default)]
    pub context: ActionContext,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuntimeDecisionFeedbackReported {
    pub hardknock_session_id: String,
    pub feedback: crate::runtime::RuntimeDecisionFeedback,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionAuthority {
    Experience,
    Reflex,
    UserPolicy,
    ExternalPolicy,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRef {
    pub id: String,
    pub kind: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "snake_case", deny_unknown_fields)]
pub enum ActionDecision {
    Continue,
    Advise {
        message: String,
        evidence: Vec<EvidenceRef>,
    },
    Warn {
        message: String,
        evidence: Vec<EvidenceRef>,
    },
    Replan {
        reason: String,
        evidence: Vec<EvidenceRef>,
    },
    RequireApproval {
        reason: String,
        evidence: Vec<EvidenceRef>,
    },
    Block {
        reason: String,
        authority: DecisionAuthority,
    },
}
impl ActionDecision {
    pub fn references_lesson(&self, id: &str) -> bool {
        match self {
            Self::Advise { evidence, .. }
            | Self::Warn { evidence, .. }
            | Self::Replan { evidence, .. }
            | Self::RequireApproval { evidence, .. } => evidence
                .iter()
                .any(|reference| reference.kind == "lesson" && reference.id == id),
            Self::Continue | Self::Block { .. } => false,
        }
    }
    pub fn message(&self) -> Option<&str> {
        match self {
            Self::Continue => None,
            Self::Advise { message, .. } | Self::Warn { message, .. } => Some(message),
            Self::Replan { reason, .. }
            | Self::RequireApproval { reason, .. }
            | Self::Block { reason, .. } => Some(reason),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArtifactRef {
    pub uri: String,
    #[serde(default)]
    pub description: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionResult {
    pub success: bool,
    #[serde(default)]
    pub exit_code: Option<i32>,
    #[serde(default)]
    pub error_class: Option<String>,
    #[serde(default)]
    pub output_summary: Option<String>,
    #[serde(default)]
    pub artifacts: Vec<ArtifactRef>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActionCompleted {
    pub hardknock_session_id: String,
    pub action_id: String,
    pub action: NormalizedAction,
    pub result: ActionResult,
    pub duration_ms: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RunCompleted {
    pub hardknock_session_id: String,
    /// Stable per turn, including retries of delivery. Never an agent success assertion.
    pub run_id: String,
    #[serde(default)]
    pub success: Option<bool>,
    #[serde(default)]
    pub final_message: Option<String>,
    pub duration_ms: u64,
    #[serde(default)]
    pub termination: RunTermination,
    #[serde(default)]
    pub external_metadata: Value,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunTermination {
    #[default]
    Completed,
    Interrupted,
    TimedOut,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectionReason {
    ContextMismatch,
    EnvironmentChanged,
    ContradictedByObservation,
    AlternativeUnavailable,
    Other,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LessonFeedback {
    pub hardknock_session_id: String,
    pub lesson_id: String,
    pub reason: RejectionReason,
    #[serde(default)]
    pub detail: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentMessage {
    pub hardknock_session_id: String,
    /// An explicit conclusion/summary, not a prompt, transcript or reasoning trace.
    pub summary: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceRequested {
    pub hardknock_session_id: String,
    pub claim_id: crate::core::ClaimId,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidencePathReported {
    pub hardknock_session_id: String,
    /// Structured conclusion and observable execution context only. Hidden
    /// reasoning, scratchpads, and complete prompts are outside the protocol.
    pub path: crate::epistemic::EvidencePath,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceChallengeRequested {
    pub hardknock_session_id: String,
    pub claim_id: crate::core::ClaimId,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceAssessmentUpdated {
    pub hardknock_session_id: String,
    pub assessment: crate::epistemic::FusedEvidenceAssessment,
}

/// Bounded predictive projection messages. These carry normalized state and
/// artifact references only; they are not a second runtime transcript.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrajectorySignal {
    pub hardknock_session_id: String,
    pub trajectory_id: crate::core::TrajectoryId,
    pub point_index: u64,
    pub signal: crate::predictive::RiskSignal,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FailureForecastUpdated {
    pub hardknock_session_id: String,
    pub forecast: crate::predictive::FailureForecast,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreventiveInterventionSuggested {
    pub hardknock_session_id: String,
    pub forecast_id: crate::core::FailureForecastId,
    pub intervention: crate::predictive::PreventiveIntervention,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PreventiveInterventionApplied {
    pub hardknock_session_id: String,
    pub forecast_id: crate::core::FailureForecastId,
    pub intervention_id: crate::core::PreventiveInterventionId,
    pub evidence: Vec<crate::predictive::TrajectoryEvidenceRef>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForecastOutcome {
    pub hardknock_session_id: String,
    pub feedback: crate::predictive::ForecastFeedback,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionEnded {
    pub hardknock_session_id: String,
}
pub use crate::budget::ExperienceBudget;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExperimentRequested {
    pub hardknock_session_id: String,
    pub request_id: crate::core::ExperimentRequestId,
    pub question: String,
    #[serde(default)]
    pub hypothesis: Option<String>,
    pub candidates: Vec<crate::experimentation::ExperimentCandidate>,
    pub evaluator: crate::evaluation::EvaluationSpec,
    #[serde(default)]
    pub budget: ExperienceBudget,
    #[serde(default)]
    pub criteria: crate::experimentation::ComparisonCriteria,
    #[serde(default)]
    pub capabilities: crate::experimentation::ExperimentCapabilities,
    #[serde(default)]
    pub intent: crate::experimentation::ExperimentIntent,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "event",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum AgentEvent {
    CurriculumRequested(CurriculumRequested),
    CurriculumStarted {
        hardknock_session_id: String,
        curriculum_id: crate::core::CurriculumId,
    },
    CurriculumProgress {
        hardknock_session_id: String,
        curriculum_id: crate::core::CurriculumId,
        #[serde(default)]
        after: u64,
    },
    CurriculumCancelled {
        hardknock_session_id: String,
        curriculum_id: crate::core::CurriculumId,
    },
    SkillPackageRequested {
        hardknock_session_id: String,
        skill: String,
        #[serde(default = "curriculum_profile")]
        profile: String,
    },
    SessionStarted(SessionStarted),
    ContextRequested(ContextRequested),
    ActionProposed(ActionProposed),
    RuntimeDecisionRequested(RuntimeDecisionRequested),
    RuntimeDecisionMade {
        hardknock_session_id: String,
        decision_id: crate::core::RuntimeDecisionId,
    },
    RuntimeDecisionFeedback(RuntimeDecisionFeedbackReported),
    EvidenceRequested(EvidenceRequested),
    EvidencePathReported(Box<EvidencePathReported>),
    EvidenceChallengeRequested(EvidenceChallengeRequested),
    EvidenceAssessmentUpdated(EvidenceAssessmentUpdated),
    EffectProposed(EffectProposal),
    /// Capability-token-authenticated effect interface for an isolated Reality.
    /// Transport authentication binds the caller to this exact Reality ID.
    RealityEffectProposed {
        reality_id: crate::core::RealityId,
        request: crate::effects::EffectRequest,
    },
    RealityEffectStatus {
        reality_id: crate::core::RealityId,
        effect_id: crate::core::EffectId,
    },
    RealityEffectDiscardRequested {
        reality_id: crate::core::RealityId,
        effect_id: crate::core::EffectId,
    },
    EffectCommitRequested {
        hardknock_session_id: String,
        effect_id: crate::core::EffectId,
    },
    EffectDiscardRequested {
        hardknock_session_id: String,
        effect_id: crate::core::EffectId,
    },
    EffectStatus {
        hardknock_session_id: String,
        effect_id: crate::core::EffectId,
    },
    EffectReconcileRequested {
        hardknock_session_id: String,
        effect_id: crate::core::EffectId,
    },
    ActionCompleted(ActionCompleted),
    AgentMessage(AgentMessage),
    RunCompleted(RunCompleted),
    SessionEnded(SessionEnded),
    LessonRejected(LessonFeedback),
    ExperimentRequested(ExperimentRequested),
    ExperimentProgress {
        hardknock_session_id: String,
        experiment_id: crate::core::ExperimentId,
        #[serde(default)]
        after: u64,
    },
    ExperimentCancelled {
        hardknock_session_id: String,
        experiment_id: crate::core::ExperimentId,
    },
    Status,
    Sessions,
    Inspect {
        hardknock_session_id: String,
    },
    RunStatus {
        hardknock_session_id: String,
        run_id: String,
    },
    Events {
        #[serde(default)]
        after: u64,
    },
    RefreshCache,
    Shutdown,
}
fn curriculum_profile() -> String {
    "resilience-basic".into()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurriculumRequested {
    pub hardknock_session_id: String,
    pub request_id: crate::core::CurriculumId,
    pub target: CurriculumRequestTarget,
    #[serde(default = "curriculum_profile")]
    pub profile: String,
    pub budget: CurriculumRequestBudget,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum CurriculumRequestTarget {
    Skill { skill: String },
    TaskFamily { task_family: String },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CurriculumRequestBudget {
    pub max_trials: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExperienceBrief {
    pub id: String,
    pub kind: String,
    pub summary: String,
    pub confidence: f64,
    pub relevance: f64,
    pub scope: String,
    pub evidence_count: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionStartResponse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs_context: Option<crate::applicability::Reason>,
    pub hardknock_session_id: String,
    pub relevant_experience: Vec<ExperienceBrief>,
    pub context_document: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub development_context: Option<serde_json::Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdapterCompatibility {
    pub adapter_version: String,
    pub external_version: String,
    pub supported: bool,
    pub schema_verified: bool,
}
