// SPDX-License-Identifier: Apache-2.0

use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
};

use clap::{Args, Parser, Subcommand, ValueEnum};
use serde::Serialize;
mod abstraction;
pub(crate) mod assurance;
pub(crate) mod attestation;
pub(crate) mod capability;
mod causal;
mod composition;
pub mod curriculum;
mod demo;
mod development;
mod economics;
mod effects;
mod epistemic;
mod experimentation;
mod federation;
mod guard_candidate;
pub mod integrations;
mod knowledge;
pub mod learning;
pub(crate) mod maintenance;
pub mod mcp;
mod plan;
mod portable;
mod predictive;
mod resilience;
pub(crate) mod runtime;
pub mod setup;
mod sharing;
mod team;
pub(crate) mod tools;
mod transfer;
use resilience::{ChaosCommand, EnvelopeCommand, RecoveryCommand, ReflexCommand, SkillCommand};

use crate::{
    Error, Result,
    agent::{AgentAdapter, GenericShellAdapter},
    application::RunLearningOptions,
    cancellation::Cancellation,
    core::{
        AgentIdentity, ArtifactRef, CommandSpec, EnvironmentMode, ExecutionId, ExecutionRecord,
        ExperienceId, ExperimentId, LessonId, Reality, RealityId, RealityStatus,
    },
    dojo::{GitRealityProvider, RealityProvider, capture_state, resolve_home},
    evaluation::EvaluationSpec,
    experience::{Experience, ExperienceContext, ReplaySpec},
    experiment::{Experiment, ExperimentConclusion, ExperimentEngine, ExperimentStatus},
    explanation::Explanation,
    learning_loop::{LearningRunOptions, execute_learning_run},
    lesson::{ActionPattern, ConfidencePolicy, HeuristicConfidence, Lesson},
    reflection::{CandidateHypothesis, ManualReflection, ReflectionProvider},
    retrieval::{
        DeterministicRetriever, LessonRetriever, QueryContext, RetrievalOptions, RetrievalReport,
    },
    store::{
        CapabilityStore, ExperienceQuery, ExperienceStore, ExperienceSummary, LessonQuery,
        LessonStore, LessonSummary, Store, artifact,
    },
    workflow::{RunRequest, RunResult},
};

pub const ISOLATION_WARNING: &str = "Dojo backend: git-worktree\nIsolation: repository filesystem only (not a security sandbox)\nNetwork: shared\nCredentials: shared\nHost filesystem outside worktree: accessible\nExternal effects: shared unless explicitly routed through a governed effect adapter; arbitrary shell/network calls are not intercepted\nGit objects, refs, and repository configuration: shared\nOnly run trusted commands. Default cleanup removes trial changes after capturing a diff.";

#[derive(Debug, Parser)]
#[command(
    name = "hardknock",
    version,
    about = "Stop AI agents from repeating the same mistakes. Start with hardknock demo."
)]
pub struct Cli {
    #[arg(
        long,
        global = true,
        help = "Emit JSON results on stdout and JSON diagnostics on stderr"
    )]
    pub json: bool,
    #[arg(long, global = true, conflicts_with_all = ["json", "verbose"], help = "Suppress normal output; never suppress safety warnings")]
    pub quiet: bool,
    #[arg(
        long,
        global = true,
        help = "Enable debug logs on stderr (or use RUST_LOG)"
    )]
    pub verbose: bool,
    #[arg(long, global = true)]
    pub no_emoji: bool,
    #[arg(
        long,
        global = true,
        env = "HARDKNOCK_HOME",
        help = "Dedicated data directory; defaults to ~/.hardknock"
    )]
    pub home: Option<PathBuf>,
    #[arg(
        long,
        global = true,
        default_value = ".",
        help = "Source Git repository (requires a clean committed snapshot)"
    )]
    pub repo: PathBuf,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Initialize the private ledger outside the project.
    #[command(display_order = 1)]
    Init,
    /// Configure quiet learning, review candidates and approve local checks.
    Learning {
        #[command(subcommand)]
        command: learning::LearningCommand,
    },
    /// Inspect adapter installation and binary paths without changing state.
    Connections,
    /// Remove all managed adapters and service integration, preserving evidence.
    Disconnect {
        #[arg(long)]
        dry_run: bool,
    },
    /// Verify a generated-file correction and transfer it to a fresh offline session.
    #[command(display_order = 2)]
    Demo,
    Review {
        #[command(subcommand)]
        command: team::ReviewCommand,
    },
    Team {
        #[command(subcommand)]
        command: team::TeamCommand,
    },
    Delegation {
        #[command(subcommand)]
        command: team::DelegationCommand,
    },
    Plan {
        #[command(subcommand)]
        command: plan::PlanCommand,
    },
    Compose {
        #[command(subcommand)]
        command: composition::ComposeCommand,
    },
    GuardCandidate {
        #[command(subcommand)]
        command: guard_candidate::GuardCandidateCommand,
    },
    /// Inspect deterministic operational knowledge.
    Knowledge {
        #[arg(long, global = true, conflicts_with = "hierarchy_id")]
        hierarchy: Option<PathBuf>,
        #[arg(long, global = true, id = "hierarchy_id")]
        id: Option<crate::core::KnowledgeHierarchyId>,
        #[command(subcommand)]
        command: knowledge::KnowledgeCommand,
    },
    /// Inspect normalized short-horizon execution trajectories.
    Trajectory {
        #[command(subcommand)]
        command: predictive::TrajectoryCommand,
    },
    /// Discover and inspect structural experience patterns.
    Pattern {
        #[command(subcommand)]
        command: abstraction::PatternCommand,
    },
    /// Propose, transfer-test, validate, and resolve abstract operational knowledge.
    Abstract {
        #[command(subcommand)]
        command: abstraction::AbstractCommand,
    },
    /// Inspect, explain, replay, and calibrate evidence-backed failure forecasts.
    Forecast {
        #[command(subcommand)]
        command: predictive::ForecastCommand,
    },
    /// Test explicit causal hypotheses through controlled local interventions.
    Causal {
        #[command(subcommand)]
        command: causal::CausalCommand,
    },
    /// Inspect adaptive runtime configuration, outcomes, gaps, and benchmarks.
    Runtime {
        #[command(subcommand)]
        command: runtime::RuntimeCommand,
    },
    /// Simulate, compare, replay, and audit evidence-guided decisions.
    Decision {
        #[command(subcommand)]
        command: runtime::DecisionCommand,
    },
    /// Inspect known evidence dependencies, diversity, fusion, and challenge gaps.
    Epistemic {
        #[command(subcommand)]
        command: epistemic::EpistemicCommand,
    },
    /// Define, validate, inspect, and revision behavioral contracts.
    Contract {
        #[command(subcommand)]
        command: assurance::ContractCommand,
    },
    /// Evaluate, export, verify, compare, and revoke empirical assurance.
    Assurance {
        #[command(subcommand)]
        command: assurance::AssuranceCommand,
    },
    /// Register and execute portable, least-authority tools.
    Tool {
        #[command(subcommand)]
        command: tools::ToolCommand,
    },
    /// Inspect and verify immutable per-tool execution attestations.
    Attestation {
        #[command(subcommand)]
        command: attestation::AttestationCommand,
    },
    /// Inspect, explain, audit, compare, and revoke execution capabilities.
    Capability {
        #[command(subcommand)]
        command: capability::CapabilityCommand,
    },
    /// Prepare, inspect, explicitly commit, discard, and reconcile governed effects.
    Effect {
        #[command(subcommand)]
        command: effects::EffectCommand,
    },
    /// Manage local cryptographic peer relationships.
    Peer {
        #[command(subcommand)]
        command: federation::PeerCommand,
    },
    /// Inspect the local distributed-experience node identity and environment.
    Node {
        #[command(subcommand)]
        command: federation::NodeCommand,
    },
    /// Exchange signed, cursor-based experience envelopes with configured peers.
    Sync {
        #[command(subcommand)]
        command: federation::SyncCommand,
    },
    /// Export, import, reproduce, and inspect signed external evidence.
    Federate {
        #[command(subcommand)]
        command: federation::FederateCommand,
    },
    /// Trace local and cross-node evidence lineage.
    Provenance { object: String },
    /// Inspect and experimentally resolve local/remote evidence conflicts.
    Conflict {
        #[command(subcommand)]
        command: federation::ConflictCommand,
    },
    /// Inspect reconstructable, scoped development profiles.
    Profile {
        #[command(subcommand)]
        command: development::ProfileCommand,
    },
    /// Compare recorded, comparable profile windows.
    Growth(development::SubjectArgs),
    /// Inspect append-only evidence and revision events.
    Timeline(development::TimelineArgs),
    Revalidation {
        #[command(subcommand)]
        command: development::RevalidationCommand,
    },
    Episode {
        #[command(subcommand)]
        command: development::EpisodeCommand,
    },
    Benchmark {
        #[command(subcommand)]
        command: development::BenchmarkCommand,
    },
    /// Local database and experience health; never runs experiments.
    #[command(display_order = 6)]
    Doctor {
        /// Return non-zero when production-readiness checks are degraded or fail.
        #[arg(long)]
        strict: bool,
    },
    /// Create a verified SQLite and artifact backup without overwriting a destination.
    Backup { destination: PathBuf },
    /// Restore a verified backup into its original new or empty data home.
    Restore {
        #[arg(long, required = true)]
        verify: bool,
        backup: PathBuf,
    },
    /// Inspect database migration requirements without changing the data home.
    Migration {
        #[command(subcommand)]
        command: maintenance::MigrationCommand,
    },
    /// Inspect and explicitly apply bounded artifact retention.
    Storage {
        #[command(subcommand)]
        command: maintenance::StorageCommand,
    },
    /// Plan and explicitly run bounded experience curricula.
    Curriculum {
        #[command(subcommand)]
        command: curriculum::CurriculumCommand,
    },
    /// Group task contexts using explicit examples.
    TaskFamily {
        #[command(subcommand)]
        command: curriculum::TaskFamilyCommand,
    },
    /// Manage the authenticated local lifecycle Bridge.
    Bridge {
        #[command(subcommand)]
        command: integrations::BridgeCommand,
    },
    /// Install and diagnose native adapters.
    #[command(alias = "integration")]
    Integrate {
        #[command(subcommand)]
        command: integrations::IntegrationCommand,
    },
    /// Serve the portable, bounded Model Context Protocol integration.
    Mcp {
        #[command(subcommand)]
        command: mcp::McpCommand,
    },
    /// Plan and apply a private, single-user production installation.
    #[command(visible_alias = "connect", display_order = 3)]
    Setup(setup::SetupArgs),
    /// Create a recovery point, migrate once, and refresh managed installation files.
    Upgrade(setup::SetupArgs),
    /// Revalidate and repair files owned by the managed installation.
    Repair(setup::SetupArgs),
    /// Remove only managed adapters and service files; preserve data by default.
    Uninstall(setup::UninstallArgs),
    /// Native hook entry point; bounded JSON is read from stdin.
    IntegrationEvent {
        #[arg(long, value_enum)]
        agent: integrations::HookAgent,
    },
    Agent {
        #[command(subcommand)]
        command: integrations::AgentCommand,
    },
    Events {
        #[command(subcommand)]
        command: integrations::EventsCommand,
    },
    /// Run controlled local adversity around a healthy strategy.
    Chaos {
        #[command(subcommand)]
        command: ChaosCommand,
    },
    /// Inspect sparse, empirically tested operating conditions.
    Envelope {
        #[command(subcommand)]
        command: EnvelopeCommand,
    },
    /// Test and explicitly activate scoped early-failure rules.
    Reflex {
        #[command(subcommand)]
        command: ReflexCommand,
    },
    /// Test procedures after reproducing a failure.
    Recovery {
        #[command(subcommand)]
        command: RecoveryCommand,
    },
    /// Manually register known-successful replayable procedures.
    Skill {
        #[command(subcommand)]
        command: SkillCommand,
    },
    /// Explain the latest recorded behavioral influence or a selected Experience.
    Why {
        #[arg(long)]
        experience: Option<ExperienceId>,
        #[arg(long, conflicts_with = "experience")]
        experiment: Option<ExperimentId>,
        #[arg(long, conflicts_with_all = ["experience", "experiment"])]
        decision: Option<crate::core::RuntimeDecisionId>,
        #[arg(
            long,
            conflicts_with_all = ["experience", "experiment", "decision"]
        )]
        forecast: Option<crate::core::FailureForecastId>,
    },
    /// Count recorded evidence and Lesson states.
    #[command(display_order = 4)]
    Status,
    /// Run a noninteractive command in a detached worktree; capture output and diff.
    Run(RunArgs),
    /// Stop guessing: try explicit alternatives from an equivalent committed state.
    Try(experimentation::TryArgs),
    /// Inspect and manage disposable Git working states.
    Reality {
        #[command(subcommand)]
        command: RealityCommand,
    },
    /// Inspect immutable evaluated observations.
    Experience {
        #[command(subcommand)]
        command: ExperienceCommand,
    },
    /// Allocate bounded experiments to the most useful evidence gaps.
    Explore {
        #[command(subcommand)]
        command: economics::ExploreCommand,
    },
    /// Inspect private, independently evaluated Bridge sequences.
    Episodes {
        #[command(subcommand)]
        command: EpisodeCommand,
    },
    /// Propose and inspect scoped, revisable Lessons.
    #[command(visible_alias = "lessons", display_order = 5)]
    Lesson {
        #[command(subcommand)]
        command: LessonCommand,
    },
    /// Run and inspect controlled baseline/alternative comparisons.
    Experiment {
        #[command(subcommand)]
        command: ExperimentCommand,
    },
    /// Inspect raw process records (not evaluated Experiences).
    Execution {
        #[command(subcommand)]
        command: ExecutionCommand,
    },
}

#[derive(Debug, Args)]
#[command(group(clap::ArgGroup::new("runner").required(true).args(["agent_command", "agent", "script"])))]
pub struct RunArgs {
    #[arg(long, value_enum, default_value = "git-worktree")]
    pub provider: RealityProviderChoice,
    #[arg(long = "capabilities", requires = "provider")]
    pub capability_profile: Option<String>,
    #[arg(long, requires = "capability_profile")]
    pub image: Option<String>,
    #[arg(long, help = "Maximum additional executions shared by controlled trials and retries", value_parser = clap::value_parser!(u32).range(0..=100))]
    pub experience_budget: Option<u32>,
    #[arg(
        long,
        value_enum,
        help = "Override configured runtime autonomy for this run"
    )]
    pub runtime_mode: Option<crate::runtime::RuntimeAutonomy>,
    #[arg(
        long,
        help = "Command template with exactly one complete {task} argument; no implicit shell"
    )]
    pub agent_command: Option<String>,
    #[arg(
        long,
        value_enum,
        help = "Local deterministic fixture adapter; automatically tests its failed-run hypothesis"
    )]
    pub agent: Option<BuiltinAgent>,
    #[arg(
        long,
        help = "Explicit replayable /bin/sh script in a controlled environment; the task is recorded, not substituted"
    )]
    pub script: Option<String>,
    #[arg(long, default_value_t = 300, value_parser = clap::value_parser!(u64).range(1..=86400))]
    pub timeout_secs: u64,
    #[arg(
        long = "check",
        help = "Required check, executed by /bin/sh -c; repeat for multiple checks"
    )]
    pub checks: Vec<String>,
    #[arg(
        long,
        help = "Keep the trial worktree for inspection; otherwise discard it after artifact capture"
    )]
    pub keep: bool,
    #[arg(long, conflicts_with_all=["with_experience","retry_with_experience"], help="Do not inject advice or learn/retry; still audit repeated mistakes")]
    pub no_experience: bool,
    #[arg(
        long,
        help = "Provide context files to a compatible generic/script adapter"
    )]
    pub with_experience: bool,
    #[arg(long, help = "Opt in to bounded retries using supported Lessons")]
    pub retry_with_experience: bool,
    #[arg(long,default_value_t=1,value_parser=clap::value_parser!(u32).range(0..=10))]
    pub max_retries: u32,
    #[arg(
        long = "action",
        help = "Proposed action for retrieval; repeat for multiple actions"
    )]
    pub actions: Vec<String>,
    #[command(flatten)]
    pub retrieval: RetrievalArgs,
    pub task: String,
}

#[derive(Debug, Args)]
pub struct RetrievalArgs {
    #[arg(long, default_value_t = 0.50)]
    pub min_relevance: f64,
    #[arg(long, default_value_t = 0.70)]
    pub recommend_threshold: f64,
    #[arg(long, default_value_t = 0.85)]
    pub strong_threshold: f64,
}
impl RetrievalArgs {
    fn options(&self) -> Result<RetrievalOptions> {
        let options = RetrievalOptions {
            minimum: self.min_relevance.try_into()?,
            recommend: self.recommend_threshold.try_into()?,
            strong: self.strong_threshold.try_into()?,
            include_candidates: false,
        };
        options.validate()?;
        Ok(options)
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum BuiltinAgent {
    TestAgent,
}

impl RunArgs {
    fn adapter(&self) -> Result<(CommandSpec, AgentIdentity, Option<ReplaySpec>)> {
        if let Some(template) = &self.agent_command {
            let adapter = GenericShellAdapter::new(template)?;
            return Ok((adapter.build_command(&self.task)?, adapter.identity(), None));
        }
        let script = self
            .script
            .as_deref()
            .unwrap_or("./agent-script.sh baseline");
        if script.trim().is_empty() || script.contains('\0') {
            return Err(Error::InvalidInput(
                "Script must be nonempty and contain no NUL bytes".into(),
            ));
        }
        Ok((
            CommandSpec::shell(script, EnvironmentMode::Controlled),
            AgentIdentity {
                kind: if self.agent.is_some() {
                    "test-agent"
                } else {
                    "script"
                }
                .into(),
                executable: "/bin/sh".into(),
                version: Some(env!("CARGO_PKG_VERSION").into()),
                model: None,
            },
            Some(ReplaySpec {
                script: script.into(),
                timeout_secs: self.timeout_secs,
            }),
        ))
    }
}

#[derive(Debug, Subcommand)]
pub enum EpisodeCommand {
    List,
    Candidates,
    Explain { id: String },
}

#[derive(Debug, Subcommand)]
pub enum LessonCommand {
    /// Exchange reviewed non-executable guidance through Git.
    Team {
        #[command(subcommand)]
        command: portable::Command,
    },
    /// Review and bind a supported correction to the selected local checkout.
    Bind(crate::store::BindingRequest),
    /// Remove this checkout's private mapping.
    Unbind {
        id: LessonId,
    },
    /// Preview a portable advisory and obtain its revision-specific digest.
    Review {
        id: LessonId,
        #[arg(long, value_enum, default_value = "team")]
        format: sharing::Format,
    },
    /// Emit only the reviewed advisory to stdout. Never includes commands or traces.
    Export {
        id: LessonId,
        #[arg(long, value_enum, default_value = "team")]
        format: sharing::Format,
        #[arg(long)]
        review: String,
    },
    History {
        id: LessonId,
    },
    List {
        #[arg(long)]
        include_retired: bool,
    },
    Search {
        #[arg(long, conflicts_with = "actions")]
        target: Option<String>,
        /// Constrain an edit to a repository-relative component.
        #[arg(long, conflicts_with = "actions")]
        component: Option<String>,
        /// Narrow task paths to active files. Repeat for each file.
        #[arg(long="active-file", conflicts_with_all=["actions","target"])]
        active_files: Vec<String>,
        #[arg(long = "action")]
        actions: Vec<String>,
        #[arg(long, default_value = "")]
        task: String,
        #[arg(long)]
        include_candidates: bool,
        #[arg(
            long,
            help = "Include separately labeled advisory federated candidates"
        )]
        include_federated: bool,
        #[command(flatten)]
        retrieval: RetrievalArgs,
    },
    Test {
        id: LessonId,
        #[arg(long = "check")]
        checks: Vec<String>,
        #[arg(long, default_value = "Lesson revalidation")]
        task: String,
    },
    Retire {
        id: LessonId,
        #[arg(long)]
        reason: Option<String>,
    },
    Impact {
        id: LessonId,
    },
    Quarantine {
        id: LessonId,
        #[arg(long)]
        reason: String,
    },
    Restore {
        id: LessonId,
        #[arg(long)]
        reason: String,
    },
    #[command(visible_alias = "explain")]
    Show {
        id: LessonId,
    },
    Propose {
        #[arg(long)]
        experience: ExperienceId,
        #[arg(long)]
        claim: String,
        #[arg(long)]
        avoid: String,
        #[arg(long)]
        prefer: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum ExperimentCommand {
    /// Inspect the exact paired trial operations and approval digest without running them.
    Plan {
        #[arg(long)]
        lesson: LessonId,
    },
    List {
        #[arg(long)]
        agent: Option<String>,
    },
    Show {
        id: ExperimentId,
    },
    Run {
        #[arg(long)]
        lesson: LessonId,
        /// Require a match against the digest from experiment plan.
        #[arg(long)]
        approve: Option<String>,
    },
    Replay {
        id: ExperimentId,
        #[arg(long, conflicts_with = "candidate")]
        all: bool,
        #[arg(long)]
        candidate: Option<String>,
    },
    Fork {
        id: ExperimentId,
        #[arg(long = "candidate", required = true)]
        candidates: Vec<String>,
    },
    Cancel {
        id: ExperimentId,
    },
}

#[derive(Debug, Subcommand)]
pub enum RealityCommand {
    Create {
        #[arg(long, value_enum, default_value = "git-worktree")]
        provider: RealityProviderChoice,
        #[arg(long)]
        profile: Option<String>,
        #[arg(long, requires = "profile")]
        image: Option<String>,
    },
    List,
    Tree,
    Export {
        id: RealityId,
        #[arg(long)]
        patch: PathBuf,
    },
    Show {
        id: RealityId,
    },
    Inspect {
        id: RealityId,
    },
    Freeze {
        id: RealityId,
    },
    Execute {
        id: RealityId,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
    /// Recreate the parent's original snapshot, not its current modifications.
    Fork {
        id: RealityId,
    },
    /// Show tracked and nonignored new-file changes against the starting commit.
    Diff {
        id: RealityId,
    },
    /// Delete this managed worktree, including uncommitted trial changes.
    Discard {
        id: RealityId,
    },
    /// Delete unlocked orphaned automatic-run worktrees. Stop abandoned commands first.
    Cleanup,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum RealityProviderChoice {
    GitWorktree,
    Container,
}

#[derive(Debug, Subcommand)]
pub enum ExecutionCommand {
    List,
    Show { id: ExecutionId },
}

#[derive(Debug, Subcommand)]
pub enum ExperienceCommand {
    Health(development::SubjectArgs),
    Maintain(development::SubjectArgs),
    /// Show persistent high-impact unresolved evidence gaps.
    Debt,
    List,
    Show {
        id: ExperienceId,
    },
}

#[derive(Serialize)]
#[allow(clippy::large_enum_variant)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum Response {
    Binding {
        result: serde_json::Value,
    },
    Episodes {
        result: serde_json::Value,
    },
    Demo {
        baseline: crate::experience::Outcome,
        correction: crate::experience::Outcome,
        replay: ExperimentConclusion,
        consumer: crate::experience::Outcome,
        unrelated_matches: usize,
    },
    Knowledge {
        result: serde_json::Value,
    },
    Abstraction {
        result: serde_json::Value,
    },
    Economics {
        result: serde_json::Value,
    },
    Predictive {
        result: serde_json::Value,
    },
    Runtime {
        result: serde_json::Value,
    },
    Epistemic {
        result: serde_json::Value,
    },
    Causal {
        result: serde_json::Value,
    },
    Assurance {
        result: serde_json::Value,
    },
    Tools {
        result: serde_json::Value,
    },
    Attestations {
        result: serde_json::Value,
    },
    Capability {
        result: serde_json::Value,
    },
    Effects {
        result: serde_json::Value,
    },
    Federation {
        result: serde_json::Value,
    },
    Development {
        result: serde_json::Value,
    },
    Curriculum {
        result: Box<curriculum::CurriculumResponse>,
    },
    Experimentation {
        result: Box<experimentation::ExperimentResponse>,
    },
    Integration {
        result: serde_json::Value,
    },
    Maintenance {
        result: serde_json::Value,
    },
    Protocol,
    Resilience {
        result: Box<resilience::ResilienceResponse>,
    },
    LessonSearch {
        query: Box<QueryContext>,
        report: RetrievalReport,
        team_advisory: Option<crate::store::Advisory>,
        federated: Vec<crate::federation::FederatedObject>,
    },
    Why {
        explanation: Box<Explanation>,
    },
    Status {
        counts: serde_json::Value,
    },
    RunCompleted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        runtime_decision: Option<Box<crate::runtime::RuntimeDecisionRecord>>,
        execution: Box<ExecutionRecord>,
        reality: Box<Reality>,
        experience: Box<Experience>,
        lesson: Option<Box<Lesson>>,
        experiment: Option<Box<Experiment>>,
        retries: Vec<RunResult>,
        retry_stop_reason: String,
        interrupted: bool,
    },
    Lesson {
        provenance: serde_json::Value,
        lesson: Box<Lesson>,
        hypothesis: Box<CandidateHypothesis>,
    },
    Lessons {
        lessons: Vec<LessonSummary>,
    },
    Experiment {
        experiment: Box<Experiment>,
    },
    Experiments {
        experiments: Vec<Experiment>,
        strategy_experiments: Vec<crate::experimentation::StrategyExperiment>,
    },
    ExperimentCompleted {
        experiment: Box<Experiment>,
        lesson: Box<Lesson>,
    },
    Experience {
        experience: Box<Experience>,
    },
    Experiences {
        experiences: Vec<ExperienceSummary>,
    },
    Reality {
        reality: Reality,
        #[serde(skip_serializing_if = "Option::is_none")]
        effects: Option<serde_json::Value>,
    },
    Realities {
        realities: Vec<Reality>,
    },
    Execution {
        execution: Box<ExecutionRecord>,
    },
    Executions {
        executions: Vec<ExecutionRecord>,
    },
    RealityDiff {
        reality_id: RealityId,
        artifact: ArtifactRef,
    },
    CleanupCompleted {
        discarded: Vec<RealityId>,
        skipped_active: Vec<RealityId>,
    },
}

impl Response {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Causal { result } => match result["experiment"]["status"].as_str() {
                Some("cancelled") => 5,
                Some("failed" | "rejected") => 2,
                _ => 0,
            },
            Self::Assurance { result } => assurance::exit_code(result),
            Self::Curriculum { result } => result.exit_code(),
            Self::Experimentation { result } => result.exit_code(),
            Self::Resilience { result } => result.exit_code(),
            Self::Maintenance { result }
                if result["kind"] == "experience_transfer_v1" && result["status"] == "partial" =>
            {
                2
            }
            Self::Maintenance { result }
                if result["kind"] == "doctor" && result["strict"] == true =>
            {
                result["report"]["exit_code"]
                    .as_u64()
                    .and_then(|code| u8::try_from(code).ok())
                    .unwrap_or(2)
            }
            Self::Maintenance { result }
                if matches!(
                    result["operation"].as_str(),
                    Some("setup" | "upgrade" | "repair" | "uninstall")
                ) =>
            {
                result["exit_code"]
                    .as_u64()
                    .and_then(|code| u8::try_from(code).ok())
                    .unwrap_or(2)
            }
            Self::RunCompleted {
                execution,
                experience,
                retries,
                interrupted,
                ..
            } => {
                if *interrupted
                    || matches!(self, Self::RunCompleted { experiment: Some(e), .. } if e.status == ExperimentStatus::Interrupted)
                {
                    5
                } else {
                    retries
                        .last()
                        .map(|r| r.experience.exit_code(r.execution.status))
                        .unwrap_or_else(|| experience.exit_code(execution.status))
                }
            }
            Self::ExperimentCompleted { experiment, .. } => {
                match (experiment.status, experiment.conclusion) {
                    (ExperimentStatus::Interrupted, _) => 5,
                    (_, ExperimentConclusion::Inconclusive) => 3,
                    _ => 0,
                }
            }
            _ => 0,
        }
    }

    pub fn print(&self, cli: &Cli) -> Result<()> {
        if matches!(self, Self::Protocol) {
            return Ok(());
        }
        if let Self::Integration { result } = self {
            serde_json::to_writer(&mut io::stdout().lock(), result)?;
            println!();
            return Ok(());
        }
        if cli.quiet {
            return Ok(());
        }
        let mut stdout = io::stdout().lock();
        if cli.json {
            serde_json::to_writer(&mut stdout, self)?;
            writeln!(stdout)?;
            return Ok(());
        }
        match self {
            Self::Demo { .. } => {
                writeln!(
                    stdout,
                    "Offline demo • disposable Git repository and simulated agents"
                )?;
                writeln!(
                    stdout,
                    "Agent A    Regeneration overwrote the edit to generated/client.py. Check failed."
                )?;
                writeln!(
                    stdout,
                    "           Edited templates/client.j2. Check passed."
                )?;
                writeln!(
                    stdout,
                    "Hardknock  Replayed both edits from the same commit. Verified the correction."
                )?;
                writeln!(
                    stdout,
                    "Agent B    Retrieved the lesson in a fresh session. Edited the template. Check passed."
                )?;
                writeln!(stdout, "Agent C    No lesson matched other.py.")?;
                writeln!(stdout, "Repeat failure avoided. Temporary data removed.")?;
            }
            Self::Knowledge { result } => knowledge::print(result, &mut stdout)?,
            Self::Binding { result } | Self::Episodes { result } | Self::Abstraction { result } => {
                serde_json::to_writer_pretty(&mut stdout, result)?;
                writeln!(stdout)?;
            }
            Self::Economics { result } => {
                serde_json::to_writer_pretty(&mut stdout, result)?;
                writeln!(stdout)?;
            }
            Self::Runtime { result } => runtime::print(result, &mut stdout)?,
            Self::Epistemic { result } => epistemic::print(result, &mut stdout)?,
            Self::Predictive { result } | Self::Causal { result } => {
                serde_json::to_writer_pretty(&mut stdout, result)?;
                writeln!(stdout)?;
            }
            Self::Assurance { result } => assurance::print(result, &mut stdout)?,
            Self::Tools { result } | Self::Attestations { result } => {
                serde_json::to_writer_pretty(&mut stdout, result)?;
                writeln!(stdout)?;
            }
            Self::Capability { result } => {
                serde_json::to_writer_pretty(&mut stdout, result)?;
                writeln!(stdout)?;
            }
            Self::Effects { result } => effects::print(result, &mut stdout)?,
            Self::Federation { result } => federation::print(result, &mut stdout)?,
            Self::Maintenance { result }
                if matches!(
                    cli.command,
                    Commands::Setup(_) | Commands::Disconnect { .. }
                ) && result["dry_run"] == false =>
            {
                learning::print_connection(result, &mut stdout)?;
            }
            Self::Maintenance { result } => {
                serde_json::to_writer_pretty(&mut stdout, result)?;
                writeln!(stdout)?;
            }
            Self::Curriculum { result } => result.print(&mut stdout)?,
            Self::Development { result } => development::print(result, &mut stdout)?,
            Self::Experimentation { result } => result.print(&mut stdout)?,
            Self::Integration { .. } => {}
            Self::Resilience { result } => result.print(&mut stdout)?,
            Self::RunCompleted {
                runtime_decision,
                execution,
                reality,
                experience,
                lesson,
                experiment,
                retries,
                retry_stop_reason,
                ..
            } => {
                if let Some(runtime_decision) = runtime_decision {
                    writeln!(
                        stdout,
                        "Runtime: {:?} · knowledge {:?} · {}",
                        runtime_decision.decision.kind(),
                        runtime_decision.evaluation.knowledge,
                        runtime_decision.id
                    )?;
                }
                writeln!(
                    stdout,
                    "{}Dojo · {}",
                    if cli.no_emoji { "" } else { "🌸 " },
                    reality.id
                )?;
                writeln!(
                    stdout,
                    "Process {:?} · exit {:?} · {} ms",
                    execution.status, execution.action.exit_code, execution.action.duration_ms
                )?;
                writeln!(
                    stdout,
                    "Evaluation: {:?} · {}",
                    experience.outcome, experience.evaluation.summary
                )?;
                for check in &experience.evaluation.checks {
                    writeln!(stdout, "  {:?} · {}", check.status, check.command)?;
                }
                writeln!(stdout, "Experience: {}", experience.id)?;
                print_applications(&mut stdout, experience)?;
                for signature in &experience.failure_signatures {
                    writeln!(stdout, "  signature: {}", signature.signature)?;
                }
                if let Some(lesson) = lesson {
                    if lesson.status == crate::lesson::LessonStatus::Candidate {
                        writeln!(
                            stdout,
                            "Review candidate with hardknock lessons explain {}",
                            lesson.id
                        )?;
                    }
                    if experiment.is_some() {
                        writeln!(
                            stdout,
                            "Candidate created: {} · initial confidence {:.2}",
                            lesson.id,
                            f64::from(HeuristicConfidence.initial())
                        )?;
                    }
                    if let Some(experiment) = experiment {
                        print_experiment(&mut stdout, experiment)?;
                    }
                    writeln!(
                        stdout,
                        "Lesson: {:?} · confidence {:.2}",
                        lesson.status,
                        f64::from(lesson.confidence)
                    )?;
                    if retries.is_empty()
                        && experience.outcome == crate::experience::Outcome::Failure
                    {
                        writeln!(
                            stdout,
                            "Original task was not retried; its evaluation remains {:?}.",
                            experience.outcome
                        )?;
                    }
                }
                for (index, retry) in retries.iter().enumerate() {
                    writeln!(
                        stdout,
                        "Retry {}: {:?} · {}",
                        index + 1,
                        retry.experience.outcome,
                        retry.experience.id
                    )?;
                    print_applications(&mut stdout, &retry.experience)?;
                }
                if !retries.is_empty() {
                    writeln!(
                        stdout,
                        "{retry_stop_reason}. Original Experience remains {:?}.",
                        experience.outcome
                    )?;
                }
                writeln!(stdout, "Execution: {}", execution.id)?;
                writeln!(
                    stdout,
                    "Reality: {:?} · {}",
                    reality.status,
                    reality.root.display()
                )?;
                writeln!(
                    stdout,
                    "stdout: {}\nstderr: {}\ndiff: {}",
                    execution.action.stdout.path.display(),
                    execution.action.stderr.path.display(),
                    execution.diff.path.display()
                )?;
            }
            Self::LessonSearch {
                report,
                federated,
                team_advisory,
                ..
            } => {
                for retrieved in &report.matches {
                    writeln!(
                        stdout,
                        "{} · relevance {:.2} · {:?} · confidence {:.2}",
                        retrieved.lesson.id,
                        f64::from(retrieved.relevance),
                        retrieved.lesson.status,
                        f64::from(retrieved.lesson.confidence)
                    )?;
                    for matched in &retrieved.matched_context {
                        writeln!(
                            stdout,
                            "  {}: {} (+{:.2})",
                            matched.signal, matched.value, matched.weight
                        )?;
                    }
                    writeln!(stdout, "  Prefer: {:?}", retrieved.lesson.prefer)?;
                }
                if let Some(item) = team_advisory {
                    writeln!(
                        stdout,
                        "TEAM · ADVISORY · {} · {}",
                        item.id, item.recommendation
                    )?;
                } else if report.matches.is_empty() {
                    writeln!(stdout, "No applicable Lessons.")?;
                }
                for excluded in &report.excluded {
                    writeln!(
                        stdout,
                        "Excluded {}: {}",
                        excluded.lesson_id, excluded.reason
                    )?;
                }
                for external in federated {
                    writeln!(stdout, "FEDERATED · ADVISORY · {}", external.id)?;
                    writeln!(
                        stdout,
                        "  producer: {} · context match {:.2}",
                        external.identity.origin_node, external.trust.context_compatibility.score
                    )?;
                    writeln!(
                        stdout,
                        "  This federated evidence has not been locally validated."
                    )?;
                }
            }
            Self::Why { explanation } => {
                writeln!(
                    stdout,
                    "Experience: {} · {:?}",
                    explanation.experience_id, explanation.outcome
                )?;
                for entry in &explanation.reflexes {
                    let m = &entry.matched;
                    writeln!(
                        stdout,
                        "Hardknock requested {:?} because {} matched ({}; confidence {:.2}).",
                        m.response,
                        m.reflex_id,
                        if m.test_only { "test only" } else { "active" },
                        f64::from(m.confidence)
                    )?;
                    writeln!(
                        stdout,
                        "  Consecutive failures: {}; no state change: {}; config changed: {}",
                        m.observed.consecutive_failures,
                        m.observed.no_state_change,
                        m.observed.config_changed
                    )?;
                    writeln!(
                        stdout,
                        "  Source: {} / {} / {}",
                        entry.source_campaign,
                        entry.source_trial.id,
                        entry.source_trial.experience_id
                    )?;
                    for lesson in &entry.lessons {
                        writeln!(stdout, "  Lesson {}: {}", lesson.id, lesson.claim)?;
                    }
                }
                for entry in &explanation.applications {
                    let a = &entry.application;
                    writeln!(
                        stdout,
                        "{} · {:?} · {:?} · relevance {:.2}",
                        a.lesson_id,
                        a.influence,
                        a.verification,
                        f64::from(a.relevance)
                    )?;
                    writeln!(
                        stdout,
                        "  {}\n  At application: revision {} · confidence {:.2}\n  Current: {:?} · confidence {:.2}\n  Source: {} · {:?}",
                        a.reason,
                        a.lesson_version,
                        f64::from(entry.lesson_at_application.confidence),
                        entry.current_lesson.status,
                        f64::from(entry.current_lesson.confidence),
                        entry.source.id,
                        entry.source.outcome
                    )?;
                    for m in &a.context_matches {
                        writeln!(stdout, "  Match: {} = {}", m.signal, m.value)?;
                    }
                    writeln!(
                        stdout,
                        "  Agent: {} ({})\n  Action: {:?} → {:?}",
                        explanation.agent.kind,
                        explanation.agent.executable,
                        entry.lesson_at_application.avoid,
                        a.resulting_action
                    )?;
                    for e in &entry.experiments {
                        writeln!(stdout, "  Evidence: {} · {:?}", e.id, e.conclusion)?;
                    }
                    for evidence in &entry.current_lesson.evidence {
                        if let crate::lesson::EvidenceRef::Experience {
                            experience_id,
                            relationship,
                        } = evidence
                        {
                            writeln!(
                                stdout,
                                "  Experience evidence: {} · {:?}",
                                experience_id, relationship
                            )?;
                        }
                    }
                }
                if explanation.applications.is_empty() {
                    writeln!(stdout, "No recorded Lesson influence for this Experience.")?;
                }
            }
            Self::Status { counts } => {
                learning::print_status(counts, &mut stdout)?;
            }
            Self::Lessons { lessons } => {
                for l in lessons {
                    writeln!(
                        stdout,
                        "{}\t{:?}\t{:.2}\t{}",
                        l.id,
                        l.status,
                        f64::from(l.confidence),
                        l.claim
                    )?;
                }
                if lessons.is_empty() {
                    writeln!(stdout, "No lessons recorded.")?;
                }
            }
            Self::Lesson {
                lesson,
                hypothesis,
                provenance,
            } => {
                writeln!(
                    stdout,
                    "{} · {:?} · confidence {:.2} · revision {}",
                    lesson.id,
                    lesson.status,
                    f64::from(lesson.confidence),
                    lesson.version
                )?;
                writeln!(
                    stdout,
                    "Claim: {}\nRationale: {}\nSource Experience: {}\nHypothesis: {} ({})",
                    lesson.claim,
                    lesson.rationale,
                    lesson.source_experience,
                    hypothesis.id,
                    hypothesis.generated_by.kind
                )?;
                writeln!(
                    stdout,
                    "Agent evidence (cross-agent replication does not imply independence):"
                )?;
                serde_json::to_writer_pretty(&mut stdout, provenance)?;
                writeln!(stdout)?;
                serde_json::to_writer_pretty(&mut stdout, lesson)?;
                writeln!(stdout)?;
            }
            Self::Experiments {
                experiments,
                strategy_experiments,
            } => {
                for e in strategy_experiments {
                    writeln!(
                        stdout,
                        "{} · {:?} · {} · {}",
                        e.id, e.status, e.request.requested_by.kind, e.request.question
                    )?;
                }
                for e in experiments {
                    writeln!(
                        stdout,
                        "{}\t{:?}\t{:?}\t{}",
                        e.id, e.status, e.conclusion, e.lesson_id
                    )?;
                }
                if experiments.is_empty() {
                    writeln!(stdout, "No experiments recorded.")?;
                }
            }
            Self::Experiment { experiment } | Self::ExperimentCompleted { experiment, .. } => {
                print_experiment(&mut stdout, experiment)?
            }
            Self::Experience { experience } => {
                serde_json::to_writer_pretty(&mut stdout, experience)?;
                writeln!(stdout)?;
            }
            Self::Experiences { experiences } => {
                for e in experiences {
                    writeln!(stdout, "{}\t{:?}\t{}", e.id, e.outcome, e.goal)?;
                }
                if experiences.is_empty() {
                    writeln!(stdout, "No experiences recorded.")?;
                }
            }
            Self::Reality { reality, effects } => {
                writeln!(
                    stdout,
                    "{}\t{:?}\t{}",
                    reality.id,
                    reality.status,
                    reality.root.display()
                )?;
                if let Some(effects) = effects {
                    writeln!(
                        stdout,
                        "External Effects\n  proposed {}\n  prepared {}\n  committed {}\n  discarded {}",
                        effects["proposed"].as_u64().unwrap_or(0),
                        effects["prepared"].as_u64().unwrap_or(0),
                        effects["committed"].as_u64().unwrap_or(0),
                        effects["discarded"].as_u64().unwrap_or(0)
                    )?;
                }
            }
            Self::Realities { realities } => {
                for r in realities {
                    writeln!(stdout, "{}\t{:?}\t{}", r.id, r.status, r.root.display())?;
                }
                if realities.is_empty() {
                    writeln!(stdout, "No realities recorded.")?;
                }
            }
            Self::Execution { execution } => {
                serde_json::to_writer_pretty(&mut stdout, execution)?;
                writeln!(stdout)?;
            }
            Self::Executions { executions } => {
                for e in executions {
                    writeln!(stdout, "{}\t{:?}\t{}", e.id, e.status, e.reality_id)?;
                }
                if executions.is_empty() {
                    writeln!(stdout, "No executions recorded.")?;
                }
            }
            Self::RealityDiff { artifact, .. } => {
                io::copy(&mut fs::File::open(&artifact.path)?, &mut stdout)?;
            }
            Self::CleanupCompleted {
                discarded,
                skipped_active,
            } => writeln!(
                stdout,
                "Discarded {} orphaned realities; skipped {} active realities.",
                discarded.len(),
                skipped_active.len()
            )?,
            Self::Protocol => {}
        }
        Ok(())
    }
}

fn print_advice(advice: &crate::application::PreparedAdvice, json: bool) -> Result<()> {
    let delivered: Vec<_> = advice
        .report
        .matches
        .iter()
        .filter(|r| advice.delivered.contains(&r.lesson.id))
        .collect();
    let mut out = io::stderr().lock();
    if json {
        let lessons: Vec<_> = delivered
            .iter()
            .map(|r| {
                serde_json::json!({
                    "lesson_id":r.lesson.id,"relevance":r.relevance,
                    "confidence":r.lesson.confidence,"prefer":r.lesson.prefer,
                    "context_matches":r.matched_context,
                })
            })
            .collect();
        serde_json::to_writer(
            &mut out,
            &serde_json::json!({
                "event":"relevant_experience", "delivered":lessons,
                "message":"Advice prepared before agent execution",
            }),
        )?;
        writeln!(out)?;
    } else if !delivered.is_empty() {
        writeln!(out, "Relevant experience (before execution)")?;
        for r in delivered {
            writeln!(
                out,
                "  {} · relevance {:.2} · confidence {:.2}\n  Prefer: {:?}",
                r.lesson.id,
                f64::from(r.relevance),
                f64::from(r.lesson.confidence),
                r.lesson.prefer
            )?;
        }
    }
    Ok(())
}

fn print_applications(out: &mut impl Write, experience: &Experience) -> Result<()> {
    for a in &experience.lesson_applications {
        writeln!(
            out,
            "Relevant experience: {} · {:?} · relevance {:.2} · delivered {}",
            a.lesson_id,
            a.influence,
            f64::from(a.relevance),
            a.delivered
        )?;
        writeln!(out, "  {}", a.reason)?;
    }
    if !experience.repeated_mistakes.is_empty() {
        writeln!(
            out,
            "Repeated mistakes: {}",
            experience.repeated_mistakes.len()
        )?;
    }
    Ok(())
}

fn print_experiment(out: &mut impl Write, e: &Experiment) -> Result<()> {
    writeln!(
        out,
        "Experiment: {} · {:?}\nStarting commit: {}\nSource: {}\nHypothesis: {}\nLesson: {}",
        e.id,
        e.status,
        e.starting_state.git_commit,
        e.source_experience,
        e.hypothesis_id,
        e.lesson_id
    )?;
    for t in &e.trials {
        writeln!(
            out,
            "  {} · {} · {:?}\n    trial: {} · reality: {}\n    Experience: {}",
            t.spec.name, t.spec.command, t.outcome, t.spec.id, t.reality_id, t.experience_id
        )?;
    }
    writeln!(out, "Conclusion: {:?}", e.conclusion)?;
    if let Some(failure) = &e.failure {
        writeln!(out, "Failure: {failure}")?;
    }
    Ok(())
}

pub fn warning(json: bool) -> Result<()> {
    let mut stderr = io::stderr().lock();
    if json {
        serde_json::to_writer(
            &mut stderr,
            &serde_json::json!({"event":"isolation_warning", "message":ISOLATION_WARNING}),
        )?;
        writeln!(stderr)?;
    } else {
        writeln!(stderr, "{ISOLATION_WARNING}")?;
    }
    Ok(())
}

fn container_provider<'a>(
    store: &'a Store,
    image: Option<&str>,
) -> Result<crate::capability::ContainerRealityProvider<'a>> {
    let runtime = crate::capability::ContainerRuntime::detect()?;
    crate::capability::ContainerRealityProvider::with_runtime(
        store,
        runtime,
        image.unwrap_or(crate::capability::DEFAULT_CONTAINER_IMAGE),
    )
}

pub async fn execute(cli: &Cli, cancel: &Cancellation) -> Result<Response> {
    if matches!(cli.command, Commands::Demo) {
        return demo::run(cancel, false).await;
    }
    if let Commands::Benchmark {
        command:
            development::BenchmarkCommand::Transfer {
                suite,
                report,
                live_evidence,
            },
    } = &cli.command
    {
        if suite.is_none() && !report {
            return demo::run(cancel, true).await;
        }
        return transfer::run(*suite, live_evidence.as_deref(), cancel).await;
    }
    let raw_home = cli
        .home
        .clone()
        .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".hardknock")))
        .ok_or_else(|| {
            Error::Intervention("Set HARDKNOCK_HOME or --home; HOME is unavailable.".into())
        })?;
    if let Commands::Restore { verify, backup } = &cli.command {
        return Ok(Response::Maintenance {
            result: maintenance::restore(backup, &raw_home, *verify)?,
        });
    }
    let home = resolve_home(&raw_home)?;
    if matches!(cli.command, Commands::Connections) {
        return Ok(Response::Maintenance {
            result: crate::setup::connections(&home)?,
        });
    }
    if let Commands::Backup { destination } = &cli.command {
        return Ok(Response::Maintenance {
            result: maintenance::backup(&home, destination)?,
        });
    }
    if let Commands::Migration { command } = &cli.command {
        return Ok(Response::Maintenance {
            result: maintenance::migration(command, &home)?,
        });
    }
    if let Commands::Assurance {
        command: assurance::AssuranceCommand::Verify { file },
    } = &cli.command
    {
        return Ok(Response::Assurance {
            result: assurance::verify_artifact(file)?,
        });
    }
    if let Commands::Mcp { command } = &cli.command {
        match command {
            mcp::McpCommand::Serve(args) => {
                let workspace = match &args.workspace {
                    Some(path) => resolve_home(path)?,
                    None => env::current_dir()?.canonicalize()?,
                };
                crate::mcp::serve_stdio(&home, &workspace, cancel).await?;
            }
        }
        return Ok(Response::Protocol);
    }
    if matches!(
        cli.command,
        Commands::Setup(_)
            | Commands::Upgrade(_)
            | Commands::Repair(_)
            | Commands::Uninstall(_)
            | Commands::Disconnect { .. }
    ) {
        let user_home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| Error::Intervention("HOME is required for managed setup.".into()))?
            .canonicalize()?;
        let executable = env::current_exe()?;
        let result = match &cli.command {
            Commands::Setup(args) => {
                crate::setup::apply(
                    crate::setup::Operation::Setup,
                    &home,
                    &user_home,
                    &executable,
                    args,
                )
                .await?
            }
            Commands::Upgrade(args) => {
                crate::setup::apply(
                    crate::setup::Operation::Upgrade,
                    &home,
                    &user_home,
                    &executable,
                    args,
                )
                .await?
            }
            Commands::Repair(args) => {
                crate::setup::apply(
                    crate::setup::Operation::Repair,
                    &home,
                    &user_home,
                    &executable,
                    args,
                )
                .await?
            }
            Commands::Disconnect { dry_run } => {
                crate::setup::uninstall(
                    &home,
                    &user_home,
                    &executable,
                    &setup::UninstallArgs {
                        dry_run: *dry_run,
                        remove_data: false,
                        non_interactive: true,
                    },
                )
                .await?
            }
            Commands::Uninstall(args) => {
                crate::setup::uninstall(&home, &user_home, &executable, args).await?
            }
            _ => unreachable!(),
        };
        return Ok(Response::Maintenance {
            result: serde_json::to_value(result)?,
        });
    }
    if matches!(
        cli.command,
        Commands::Bridge { .. }
            | Commands::Integrate { .. }
            | Commands::IntegrationEvent { .. }
            | Commands::Agent { .. }
            | Commands::Events { .. }
    ) {
        return Ok(Response::Integration {
            result: integrations::execute(cli, &home, cancel).await?,
        });
    }
    // Validate input before creating a database or touching a repository.
    let state = if matches!(
        cli.command,
        Commands::Run(_)
            | Commands::Init
            | Commands::Lesson {
                command: LessonCommand::Search { .. }
                    | LessonCommand::Test { .. }
                    | LessonCommand::Bind(_)
                    | LessonCommand::Unbind { .. }
            }
            | Commands::Reality {
                command: RealityCommand::Create { .. }
            }
    ) {
        let state = capture_state(&cli.repo)?;
        if home.starts_with(&state.repo_path) {
            return Err(Error::Intervention(
                "HARDKNOCK_HOME must be outside the source repository.".into(),
            ));
        }
        Some(state)
    } else {
        None
    };
    if let Commands::Run(args) = &cli.command {
        args.adapter()?;
        args.retrieval.options()?;
        EvaluationSpec {
            checks: args.checks.clone(),
        }
        .validate()?;
        if args.agent.is_some() {
            let root = &state
                .as_ref()
                .ok_or_else(|| Error::InvalidInput("Missing starting state".into()))?
                .repo_path;
            let marker = crate::experience::fixture_metadata(root).map_err(|e| Error::Intervention(format!("test-agent requires a valid initialized Hardknock fixture; see docs/experiments.md: {e}")))?;
            if !matches!(
                marker["kind"].as_str(),
                Some(
                    "pnpm-workspace-conflict"
                        | "pnpm-workspace-transfer"
                        | "pnpm-workspace-contradiction"
                        | "npm-ordinary"
                )
            ) || !matches!(marker["version"].as_u64(), Some(1 | 2))
            {
                return Err(Error::InvalidInput("Unsupported test-agent fixture".into()));
            }
        }
    }
    let team_root = if matches!(
        cli.command,
        Commands::Lesson {
            command: LessonCommand::Team { .. }
        }
    ) {
        Some(portable::checkout(&cli.repo, &home)?)
    } else {
        None
    };
    let store = Store::open(&home)?;
    if let Commands::Storage { command } = &cli.command {
        return Ok(Response::Maintenance {
            result: maintenance::storage(command, &store)?,
        });
    }
    if let Commands::Doctor { strict } = &cli.command {
        let base = development::execute(cli, &store, cancel).await?;
        return Ok(Response::Maintenance {
            result: maintenance::doctor(&store, base, *strict).await?,
        });
    }
    if let Commands::Review { command } = &cli.command {
        return Ok(Response::Knowledge {
            result: team::review(command, &store)?,
        });
    }
    if let Commands::Team { command } = &cli.command {
        return Ok(Response::Knowledge {
            result: team::execute(command, &store)?,
        });
    }
    if let Commands::Delegation { command } = &cli.command {
        return Ok(Response::Knowledge {
            result: team::delegation(command, &store)?,
        });
    }
    if let Commands::Plan { command } = &cli.command {
        return Ok(Response::Knowledge {
            result: plan::execute(command, &store, cancel).await?,
        });
    }
    if let Commands::Compose { command } = &cli.command {
        return Ok(Response::Knowledge {
            result: composition::execute(command, &store, cancel).await?,
        });
    }
    if let Commands::GuardCandidate { command } = &cli.command {
        return Ok(Response::Knowledge {
            result: guard_candidate::execute(command, &store)?,
        });
    }
    if matches!(&cli.command, Commands::Knowledge { .. }) {
        return Ok(Response::Knowledge {
            result: knowledge::execute(&cli.command, &store)?,
        });
    }
    if abstraction::handles(&cli.command) {
        return Ok(Response::Abstraction {
            result: abstraction::execute(cli, &store)?,
        });
    }
    if economics::handles(&cli.command) {
        return Ok(Response::Economics {
            result: economics::execute(cli, &store)?,
        });
    }
    if matches!(
        &cli.command,
        Commands::Trajectory { .. } | Commands::Forecast { .. }
    ) || matches!(&cli.command, Commands::Provenance { object } if object.starts_with("early-warning-") || object.starts_with("forecast-"))
        || matches!(
            &cli.command,
            Commands::Why {
                forecast: Some(_),
                ..
            }
        )
    {
        return Ok(Response::Predictive {
            result: predictive::execute(cli, &store, cancel).await?,
        });
    }
    if matches!(&cli.command, Commands::Causal { .. })
        || matches!(&cli.command, Commands::Provenance { object } if object.starts_with("causal-"))
    {
        return Ok(Response::Causal {
            result: causal::execute(cli, &store, cancel).await?,
        });
    }
    if runtime::handles(&cli.command)
        || matches!(
            cli.command,
            Commands::Why {
                decision: Some(_),
                ..
            }
        )
    {
        return Ok(Response::Runtime {
            result: runtime::execute(cli, &store)?,
        });
    }
    if epistemic::handles(&cli.command) {
        return Ok(Response::Epistemic {
            result: epistemic::execute(cli, &store)?,
        });
    }
    if assurance::handles(&cli.command) {
        return Ok(Response::Assurance {
            result: assurance::execute(cli, &store)?,
        });
    }
    if tools::handles(&cli.command) {
        return Ok(Response::Tools {
            result: tools::execute(cli, &store, cancel).await?,
        });
    }
    if attestation::handles(&cli.command) {
        return Ok(Response::Attestations {
            result: attestation::execute(cli, &store)?,
        });
    }
    if capability::handles(&cli.command) {
        return Ok(Response::Capability {
            result: capability::execute(cli, &store)?,
        });
    }
    if effects::handles(&cli.command) {
        return Ok(Response::Effects {
            result: effects::execute(cli, &store)?,
        });
    }
    if federation::handles(&cli.command) {
        return Ok(Response::Federation {
            result: federation::execute(cli, &store, cancel).await?,
        });
    }
    if development::handles(&cli.command) {
        return Ok(Response::Development {
            result: development::execute(cli, &store, cancel).await?,
        });
    }
    if let Commands::Experiment {
        command: ExperimentCommand::List { agent },
    } = &cli.command
    {
        return Ok(Response::Experiments {
            experiments: if agent.is_none() {
                store.experiments()?
            } else {
                vec![]
            },
            strategy_experiments: crate::store::ExperimentStore::list(&store, agent.as_deref())?,
        });
    }
    if let Commands::Experiment {
        command: ExperimentCommand::Show { id },
    } = &cli.command
        && crate::store::ExperimentStore::get(&store, id)?.is_none()
    {
        return Ok(Response::Experiment {
            experiment: Box::new(store.experiment(id)?),
        });
    }
    if experimentation::handles(&cli.command) {
        return Ok(Response::Experimentation {
            result: Box::new(experimentation::execute(cli, &store, cancel).await?),
        });
    }
    let provider = GitRealityProvider::new(&store);
    match &cli.command {
        Commands::Review { .. }
        | Commands::Team { .. }
        | Commands::Delegation { .. }
        | Commands::Plan { .. }
        | Commands::Compose { .. }
        | Commands::GuardCandidate { .. }
        | Commands::Knowledge { .. }
        | Commands::Pattern { .. }
        | Commands::Abstract { .. } => {
            Err(Error::InvalidInput("Abstraction dispatch failed".into()))
        }
        Commands::Explore { .. }
        | Commands::Experience {
            command: ExperienceCommand::Debt,
        } => Err(Error::InvalidInput(
            "Experience economics dispatch failed".into(),
        )),
        Commands::Runtime { .. } | Commands::Decision { .. } => {
            Err(Error::InvalidInput("Runtime dispatch failed".into()))
        }
        Commands::Trajectory { .. } | Commands::Forecast { .. } => {
            Err(Error::InvalidInput("Predictive dispatch failed".into()))
        }
        Commands::Epistemic { .. } => Err(Error::InvalidInput("Epistemic dispatch failed".into())),
        Commands::Causal { .. } => Err(Error::InvalidInput("Causal dispatch failed".into())),
        Commands::Contract { .. } | Commands::Assurance { .. } => {
            Err(Error::InvalidInput("Assurance dispatch failed".into()))
        }
        Commands::Tool { .. } | Commands::Attestation { .. } => Err(Error::InvalidInput(
            "Tool or attestation dispatch failed".into(),
        )),
        Commands::Capability { .. } => {
            Err(Error::InvalidInput("Capability dispatch failed".into()))
        }
        Commands::Effect { .. } => Err(Error::InvalidInput("Effect dispatch failed".into())),
        Commands::Node { .. }
        | Commands::Sync { .. }
        | Commands::Peer { .. }
        | Commands::Federate { .. }
        | Commands::Provenance { .. }
        | Commands::Conflict { .. } => {
            Err(Error::InvalidInput("Federation dispatch failed".into()))
        }
        Commands::Profile { .. }
        | Commands::Growth(_)
        | Commands::Timeline(_)
        | Commands::Revalidation { .. }
        | Commands::Episode { .. }
        | Commands::Benchmark { .. }
        | Commands::Doctor { .. } => Err(Error::InvalidInput("Development dispatch failed".into())),
        Commands::Backup { .. }
        | Commands::Restore { .. }
        | Commands::Migration { .. }
        | Commands::Storage { .. }
        | Commands::Mcp { .. }
        | Commands::Setup(_)
        | Commands::Upgrade(_)
        | Commands::Repair(_)
        | Commands::Connections
        | Commands::Disconnect { .. }
        | Commands::Uninstall(_) => Err(Error::InvalidInput("Maintenance dispatch failed".into())),
        Commands::Curriculum { .. }
        | Commands::TaskFamily { .. }
        | Commands::Skill {
            command: SkillCommand::Harden { .. } | SkillCommand::Package { .. },
        } => curriculum::execute(cli, &store, cancel).await,
        Commands::Bridge { .. }
        | Commands::Integrate { .. }
        | Commands::IntegrationEvent { .. }
        | Commands::Agent { .. }
        | Commands::Events { .. } => Err(Error::InvalidInput("Integration dispatch failed".into())),
        Commands::Chaos { .. }
        | Commands::Envelope { .. }
        | Commands::Reflex { .. }
        | Commands::Recovery { .. }
        | Commands::Skill { .. } => resilience::execute(cli, &store, cancel).await,
        Commands::Why { experience, .. } => Ok(Response::Why {
            explanation: Box::new(store.explain(experience.as_ref())?),
        }),
        Commands::Demo => unreachable!(),
        Commands::Init | Commands::Status => Ok(Response::Status {
            counts: learning::status(&store, state.as_ref(), &cli.repo)?,
        }),
        Commands::Learning { command } => Ok(Response::Maintenance {
            result: learning::execute(&store, command, &cli.repo)?,
        }),
        Commands::Run(args) => {
            if args.provider == RealityProviderChoice::GitWorktree {
                if args.capability_profile.is_some() || args.image.is_some() {
                    return Err(Error::Intervention(
                        "Git worktrees cannot enforce capability profiles; use --provider container"
                            .into(),
                    ));
                }
                warning(cli.json)?;
            }
            let state =
                state.ok_or_else(|| Error::InvalidInput("Missing starting state".into()))?;
            let (mut spec, agent, replay) = args.adapter()?;
            let fixture = if args.agent.is_some() {
                let marker = crate::experience::fixture_metadata(&state.repo_path)?;
                marker["version"] == 2
            } else {
                false
            };
            if fixture && !args.no_experience {
                spec = CommandSpec::shell("./agent-script.sh run", EnvironmentMode::Controlled);
            }
            let actions = if args.actions.is_empty() {
                if args.agent.is_some() {
                    vec![ActionPattern::shell("./agent-script.sh baseline")]
                } else {
                    args.script
                        .iter()
                        .map(|s| ActionPattern::shell(s))
                        .collect()
                }
            } else {
                args.actions
                    .iter()
                    .map(|s| ActionPattern::shell(s))
                    .collect()
            };
            let runtime_configuration = crate::bridge::config::Config::load(&store.home)?.runtime;
            let mut runtime_policy = runtime_configuration.policy_config();
            if let Some(mode) = args.runtime_mode {
                runtime_policy.autonomy = mode;
            }
            let runtime_context = {
                let experience_context = ExperienceContext::capture(
                    &state,
                    &state.repo_path,
                    EnvironmentMode::Controlled,
                )?;
                let query_context =
                    QueryContext::new(&experience_context, &args.task, actions.clone());
                let proposed_action =
                    actions
                        .first()
                        .and_then(ActionPattern::shell_script)
                        .map(|command| crate::bridge::protocol::NormalizedAction::Shell {
                            command: command.into(),
                            cwd: state.repo_path.to_string_lossy().into(),
                        });
                crate::runtime::RuntimeContextSynthesizer { store: &store }.synthesize(
                    crate::runtime::RuntimeContextRequest {
                        external_session_id: format!("cli-run:{}:{}", state.git_commit, args.task),
                        agent: agent.clone(),
                        task: crate::runtime::TaskDescriptor {
                            description: args.task.clone(),
                            family: None,
                            tags: experience_context.tags.clone(),
                        },
                        query_context,
                        proposed_action,
                        proposed_effect: None,
                        risk: None,
                        capability_context: crate::runtime::CapabilityContext {
                            required_available: true,
                            commit_authority: false,
                            effect_adapter_available: true,
                            isolation_sufficient: true,
                            isolation_level: if args.provider == RealityProviderChoice::Container {
                                crate::capability::IsolationLevel::Container
                            } else {
                                crate::capability::IsolationLevel::Cooperative
                            },
                            ..Default::default()
                        },
                        failure_signature: None,
                        consecutive_failures: 0,
                        no_state_change: false,
                        config_changed: false,
                        candidate_strategies: Vec::new(),
                        experiment_capability: crate::runtime::ExperimentCapabilitySummary {
                            mode: runtime_policy.experiment_mode,
                            safe_reality_available: true,
                            effect_safe: true,
                            budget: crate::budget::ExperienceBudget {
                                max_realities: args.experience_budget.unwrap_or(2) as usize,
                                max_agent_runs: args.experience_budget.unwrap_or(2) as usize,
                                ..Default::default()
                            },
                            budget_remaining: args.experience_budget != Some(0),
                            requirements: crate::capability::RealityRequirements {
                                filesystem_isolation: if args.provider
                                    == RealityProviderChoice::Container
                                {
                                    crate::capability::IsolationLevel::Container
                                } else {
                                    crate::capability::IsolationLevel::Cooperative
                                },
                                process_isolation: if args.provider
                                    == RealityProviderChoice::Container
                                {
                                    crate::capability::IsolationLevel::Container
                                } else {
                                    crate::capability::IsolationLevel::None
                                },
                                network_isolation: crate::capability::IsolationLevel::None,
                                credential_isolation: if args.provider
                                    == RealityProviderChoice::Container
                                {
                                    crate::capability::IsolationLevel::Container
                                } else {
                                    crate::capability::IsolationLevel::None
                                },
                                effect_gating: args.provider == RealityProviderChoice::Container,
                            },
                        },
                        known_unknowns: Vec::new(),
                        externally_supported: false,
                        envelope_position: None,
                    },
                )?
            };
            let runtime_record = crate::store::RuntimeStore::record_runtime_decision(
                &store,
                &runtime_context,
                runtime_policy.clone(),
            )?;
            if matches!(
                runtime_policy.autonomy,
                crate::runtime::RuntimeAutonomy::Adaptive
                    | crate::runtime::RuntimeAutonomy::Governed
            ) && !matches!(
                runtime_record.decision,
                crate::runtime::RuntimeDecision::Act(_)
            ) {
                return Ok(Response::Runtime {
                    result: serde_json::json!({
                        "kind":"decision_simulation",
                        "recorded":true,
                        "execution_started":false,
                        "record":runtime_record,
                    }),
                });
            }
            let request = RunRequest {
                state,
                goal: args.task.clone(),
                agent,
                command: spec,
                evaluation: EvaluationSpec {
                    checks: args.checks.clone(),
                },
                timeout_secs: args.timeout_secs,
                keep: args.keep,
                replay,
                perturbations: vec![],
                expected_fingerprint: None,
            };
            let learning = RunLearningOptions {
                enabled: !args.no_experience
                    && (args.agent.is_some() || args.with_experience || args.retry_with_experience),
                audit: args.agent.is_some() || args.no_experience,
                fixture,
                proposed_actions: actions,
                retrieval: args.retrieval.options()?,
                relations: vec![],
                on_advice: if cli.quiet {
                    None
                } else {
                    let json = cli.json;
                    Some(std::sync::Arc::new(move |advice| {
                        print_advice(advice, json)
                    }))
                },
            };
            if args.provider == RealityProviderChoice::Container {
                if args.retry_with_experience || args.max_retries != 1 {
                    return Err(Error::Intervention(
                        "V0.9 container runs record one isolated Experience; automatic retry/reflection orchestration is not yet routed through the execution proxy"
                            .into(),
                    ));
                }
                let manifest = crate::capability::builtin_profile(
                    args.capability_profile
                        .as_deref()
                        .unwrap_or("coding-offline"),
                )?;
                let run = crate::workflow::run_in_container(
                    &store,
                    request,
                    &learning,
                    manifest,
                    args.image.as_deref(),
                    cancel,
                )
                .await?;
                return Ok(Response::RunCompleted {
                    runtime_decision: Some(Box::new(runtime_record)),
                    execution: Box::new(run.execution),
                    reality: Box::new(run.reality),
                    experience: Box::new(run.experience),
                    lesson: None,
                    experiment: None,
                    retries: vec![],
                    retry_stop_reason: "Container run completed without automatic retries".into(),
                    interrupted: false,
                });
            }
            let cycle = execute_learning_run(
                &store,
                request,
                LearningRunOptions {
                    experience_budget: args.experience_budget.map(|n| {
                        crate::bridge::protocol::ExperienceBudget {
                            max_realities: n as usize,
                            max_agent_runs: n as usize,
                            max_duration_ms: None,
                            max_commands_per_reality: None,
                            ..Default::default()
                        }
                    }),
                    learning,
                    auto_reflect: args.agent.is_some() && !args.no_experience,
                    retry: args.retry_with_experience,
                    max_retries: args.max_retries,
                },
                cancel,
            )
            .await?;
            Ok(Response::RunCompleted {
                runtime_decision: Some(Box::new(runtime_record)),
                execution: Box::new(cycle.initial.execution),
                reality: Box::new(cycle.initial.reality),
                experience: Box::new(cycle.initial.experience),
                lesson: cycle.lessons.into_iter().next().map(Box::new),
                experiment: cycle.experiments.into_iter().next().map(Box::new),
                retries: cycle.retries,
                retry_stop_reason: cycle.retry_stop_reason,
                interrupted: cycle.interrupted,
            })
        }
        Commands::Episodes { command } => Ok(Response::Episodes {
            result: match command {
                EpisodeCommand::List => store.episode_report(None, false)?,
                EpisodeCommand::Candidates => store.episode_report(None, true)?,
                EpisodeCommand::Explain { id } => store.episode_report(Some(id), false)?,
            },
        }),
        Commands::Lesson { command } => match command {
            LessonCommand::Team { command } => portable::execute(
                &store,
                team_root.as_deref().expect("team checkout validated"),
                command,
            ),
            LessonCommand::Review { id, format } => sharing::share(&store, id, *format, None),
            LessonCommand::Export { id, format, review } => {
                sharing::share(&store, id, *format, Some(review))
            }
            LessonCommand::History { .. }
            | LessonCommand::Impact { .. }
            | LessonCommand::Quarantine { .. }
            | LessonCommand::Restore { .. } => {
                Err(Error::InvalidInput("Development dispatch failed".into()))
            }
            LessonCommand::List { include_retired } => Ok(Response::Lessons {
                lessons: LessonStore::list(
                    &store,
                    LessonQuery {
                        status: None,
                        include_retired: *include_retired,
                    },
                )?,
            }),
            LessonCommand::Bind(request) => Ok(Response::Binding {
                result: serde_json::to_value(
                    store.bind_lesson(state.as_ref().expect("captured checkout"), request)?,
                )?,
            }),
            LessonCommand::Unbind { id } => Ok(Response::Binding {
                result: serde_json::json!({"removed":store.unbind_lesson(id,&state.as_ref().expect("captured checkout").repo_path)?}),
            }),
            LessonCommand::Search {
                target,
                component,
                active_files,
                actions,
                task,
                include_candidates,
                include_federated,
                retrieval,
            } => {
                let state = state
                    .as_ref()
                    .ok_or_else(|| Error::InvalidInput("Missing search state".into()))?;
                let context = ExperienceContext::capture(
                    state,
                    &state.repo_path,
                    EnvironmentMode::Controlled,
                )?;
                let resolving =
                    target.is_none() && (component.is_some() || !active_files.is_empty());
                let query = QueryContext::new(
                    &context,
                    task,
                    if let Some(target) = target {
                        vec![
                            crate::applicability::ActionHint::Edit {
                                target: target.clone(),
                                component: component.clone(),
                            }
                            .pattern()?,
                        ]
                    } else if resolving {
                        vec![
                            crate::applicability::ActionHint::ResolveEdit {
                                component: component.clone(),
                                active_files: active_files.clone(),
                            }
                            .resolve(task, &[])?,
                        ]
                    } else {
                        actions.iter().map(|a| ActionPattern::shell(a)).collect()
                    },
                );
                let mut options = retrieval.options()?;
                options.include_candidates = *include_candidates;
                let report = DeterministicRetriever {
                    store: &store,
                    options,
                }
                .retrieve(&query)?;
                Ok(Response::LessonSearch {
                    team_advisory: if resolving {
                        None
                    } else {
                        store.team_advisory(&query, !report.matches.is_empty())?
                    },
                    query: Box::new(query),
                    report,
                    federated: if *include_federated {
                        store.search_federated(Some("lesson"),None)?.into_iter().filter(|o| !matches!(o.state,crate::federation::FederatedExperienceState::Rejected|crate::federation::FederatedExperienceState::Retired|crate::federation::FederatedExperienceState::LocallyContradicted)).collect()
                    } else {
                        vec![]
                    },
                })
            }
            LessonCommand::Retire { id, reason } => {
                let lesson = store.retire_lesson(id, reason.clone())?;
                Ok(Response::Lesson {
                    provenance: store.lesson_agent_provenance(&lesson.id)?,
                    hypothesis: Box::new(store.hypothesis(&lesson.hypothesis_id)?),
                    lesson: Box::new(lesson),
                })
            }
            LessonCommand::Test { id, checks, task } => {
                warning(cli.json)?;
                let state =
                    state.ok_or_else(|| Error::InvalidInput("Missing retest state".into()))?;
                let evaluation = if checks.is_empty() {
                    if crate::experience::fixture_metadata(&state.repo_path).is_err() {
                        return Err(Error::InvalidInput(
                            "Non-fixture lesson tests require at least one --check".into(),
                        ));
                    }
                    EvaluationSpec {
                        checks: vec!["./test.sh".into()],
                    }
                } else {
                    EvaluationSpec {
                        checks: checks.clone(),
                    }
                };
                let experiment = ExperimentEngine { store: &store }
                    .execute_at(id, Some((state, evaluation, task.clone())), cancel)
                    .await?;
                Ok(Response::ExperimentCompleted {
                    experiment: Box::new(experiment),
                    lesson: Box::new(store.lesson(id)?),
                })
            }
            LessonCommand::Show { id } => {
                let lesson = store.lesson(id)?;
                Ok(Response::Lesson {
                    provenance: store.lesson_agent_provenance(&lesson.id)?,
                    hypothesis: Box::new(store.hypothesis(&lesson.hypothesis_id)?),
                    lesson: Box::new(lesson),
                })
            }
            LessonCommand::Propose {
                experience,
                claim,
                avoid,
                prefer,
            } => {
                let source = store.experience(experience)?;
                let h = ManualReflection {
                    claim: claim.clone(),
                    avoid: avoid.clone(),
                    prefer: prefer.clone(),
                }
                .reflect(&source)?
                .into_iter()
                .next()
                .ok_or_else(|| Error::InvalidInput("No hypothesis proposed".into()))?;
                store.insert_hypothesis(&h)?;
                let lesson = Lesson::candidate(&h, &HeuristicConfidence);
                LessonStore::insert(&store, &lesson)?;
                Ok(Response::Lesson {
                    provenance: store.lesson_agent_provenance(&lesson.id)?,
                    lesson: Box::new(lesson),
                    hypothesis: Box::new(h),
                })
            }
        },
        Commands::Experiment { command } => match command {
            ExperimentCommand::Plan { lesson } => Ok(Response::Maintenance {
                result: ExperimentEngine { store: &store }.preview(lesson)?,
            }),
            ExperimentCommand::Run { lesson, approve } => {
                warning(cli.json)?;
                let experiment = ExperimentEngine { store: &store }
                    .execute_reviewed(lesson, approve.as_deref(), cancel)
                    .await?;
                Ok(Response::ExperimentCompleted {
                    experiment: Box::new(experiment),
                    lesson: Box::new(store.lesson(lesson)?),
                })
            }
            _ => Err(Error::InvalidInput("Experiment dispatch failed".into())),
        },
        Commands::Experience { command } => match command {
            ExperienceCommand::Health(_) | ExperienceCommand::Maintain(_) => {
                Err(Error::InvalidInput("Development dispatch failed".into()))
            }
            ExperienceCommand::Debt => Err(Error::InvalidInput(
                "Experience economics dispatch failed".into(),
            )),
            ExperienceCommand::List => Ok(Response::Experiences {
                experiences: ExperienceStore::list(&store, ExperienceQuery::default())?,
            }),
            ExperienceCommand::Show { id } => Ok(Response::Experience {
                experience: Box::new(store.experience(id)?),
            }),
        },
        Commands::Reality { command } => match command {
            RealityCommand::Tree | RealityCommand::Export { .. } => {
                Err(Error::InvalidInput("Reality dispatch failed".into()))
            }
            RealityCommand::Create {
                provider: selected,
                profile,
                image,
            } => {
                let state = state
                    .as_ref()
                    .ok_or_else(|| Error::InvalidInput("Missing starting state".into()))?;
                let reality = match selected {
                    RealityProviderChoice::GitWorktree => {
                        if profile.is_some() || image.is_some() {
                            return Err(Error::Intervention(
                                "Git worktrees cannot enforce capability profiles; use --provider container"
                                    .into(),
                            ));
                        }
                        warning(cli.json)?;
                        provider.create(state)?
                    }
                    RealityProviderChoice::Container => {
                        let manifest = crate::capability::builtin_profile(
                            profile.as_deref().unwrap_or("coding-offline"),
                        )?;
                        let container = container_provider(&store, image.as_deref())?;
                        let mut reality =
                            crate::capability::IsolatedRealityProvider::create_with_capabilities(
                                &container, state, &manifest,
                            )?;
                        let token = match capability::issue_reality_token(&store, &reality)
                            .and_then(|token| {
                                capability::publish_reality_token(&store, &reality, &token)?;
                                Ok(token)
                            }) {
                            Ok(token) => token,
                            Err(primary) => {
                                let cleanup = container.discard(&mut reality);
                                return match cleanup {
                                    Ok(()) => Err(primary),
                                    Err(cleanup) => Err(Error::Cleanup {
                                        primary: Box::new(primary),
                                        cleanup: Box::new(cleanup),
                                    }),
                                };
                            }
                        };
                        tracing::debug!(
                            reality_id = %reality.id,
                            token_id = %token.claims.id,
                            "Issued scoped Reality capability token"
                        );
                        reality
                    }
                };
                Ok(Response::Reality {
                    reality,
                    effects: None,
                })
            }
            RealityCommand::List => Ok(Response::Realities {
                realities: store.realities()?,
            }),
            RealityCommand::Show { id } => {
                let entries = crate::store::EffectStore::effects(&store, Some(id))?;
                Ok(Response::Reality {
                    reality: store.reality(id)?,
                    effects: Some(serde_json::json!({
                        "proposed":entries.iter().filter(|effect| matches!(effect.lifecycle,crate::effects::EffectLifecycle::Proposed|crate::effects::EffectLifecycle::Classified|crate::effects::EffectLifecycle::Virtualized)).count(),
                        "prepared":entries.iter().filter(|effect| effect.lifecycle==crate::effects::EffectLifecycle::Prepared).count(),
                        "committed":entries.iter().filter(|effect| effect.lifecycle==crate::effects::EffectLifecycle::Committed).count(),
                        "discarded":entries.iter().filter(|effect| effect.lifecycle==crate::effects::EffectLifecycle::Discarded).count(),
                        "unknown":entries.iter().filter(|effect| effect.lifecycle==crate::effects::EffectLifecycle::Unknown).count(),
                    })),
                })
            }
            RealityCommand::Inspect { id } => {
                let reality = store.reality(id)?;
                let effects = crate::store::EffectStore::effects(&store, Some(id))?;
                let (manifest, events, credentials) =
                    if reality.execution_boundary.manifest_id.is_some() {
                        (
                            Some(store.effective_capability_manifest(id)?),
                            store.capability_events(Some(id))?,
                            store.issued_credentials(id)?,
                        )
                    } else {
                        (None, vec![], vec![])
                    };
                let runtime = if reality.execution_boundary.provider == "container" {
                    Some(
                        store
                            .provider_runtime::<crate::capability::ContainerRuntimeMetadata>(id)?,
                    )
                } else {
                    None
                };
                let processes = if let Some(runtime) = &runtime {
                    let provider = crate::capability::ContainerRealityProvider::with_runtime(
                        &store,
                        crate::capability::ContainerRuntime::named(&runtime.runtime)?,
                        &runtime.image,
                    )?;
                    match provider.processes(&reality) {
                        Ok(processes) => serde_json::json!({"observed":true,"listing":processes}),
                        Err(error) => {
                            serde_json::json!({"observed":false,"reason":error.to_string()})
                        }
                    }
                } else {
                    serde_json::json!({"observed":false,"reason":"provider has no isolated process namespace"})
                };
                let filesystem_diff = if reality.status != RealityStatus::Discarded {
                    let diff = if reality.execution_boundary.provider == "container" {
                        crate::capability::ContainerRealityProvider::with_runtime(
                            &store,
                            crate::capability::ContainerRuntime::named(
                                &runtime.as_ref().expect("container runtime").runtime,
                            )?,
                            &runtime.as_ref().expect("container runtime").image,
                        )?
                        .diff(&reality)
                    } else {
                        provider.diff(&reality)
                    };
                    match diff {
                        Ok(bytes) => {
                            let maximum = 256 * 1024;
                            let truncated = bytes.len() > maximum;
                            let visible = &bytes[..bytes.len().min(maximum)];
                            serde_json::json!({
                                "available":true,
                                "bytes":bytes.len(),
                                "truncated":truncated,
                                "patch":String::from_utf8_lossy(visible)
                            })
                        }
                        Err(error) => {
                            serde_json::json!({"available":false,"reason":error.to_string()})
                        }
                    }
                } else {
                    serde_json::json!({"available":false,"reason":"Reality is discarded; inspect saved diff artifacts"})
                };
                let violations: Vec<_> = events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event.kind,
                            crate::capability::CapabilityEventKind::Denied
                                | crate::capability::CapabilityEventKind::ApprovalRequired
                        )
                    })
                    .collect();
                Ok(Response::Capability {
                    result: serde_json::json!({
                        "reality":reality,
                        "runtime":runtime,
                        "manifest":manifest,
                        "network_policy":manifest.as_ref().map(|manifest| &manifest.network),
                        "processes":processes,
                        "pending_effects":effects.iter().filter(|effect| effect.lifecycle == crate::effects::EffectLifecycle::Prepared).collect::<Vec<_>>(),
                        "issued_credentials":credentials,
                        "violations":violations,
                        "capability_events":events,
                        "filesystem_diff":filesystem_diff
                    }),
                })
            }
            RealityCommand::Freeze { id } => {
                let _lease = store.lock_reality(id)?;
                let mut reality = store.reality(id)?;
                if reality.execution_boundary.provider != "container" {
                    return Err(Error::Intervention(
                        "Freeze requires a container Reality".into(),
                    ));
                }
                container_provider(&store, None)?.freeze(&mut reality)?;
                Ok(Response::Reality {
                    reality,
                    effects: None,
                })
            }
            RealityCommand::Execute { id, command } => {
                let _lease = store.lock_reality(id)?;
                let reality = store.reality(id)?;
                if reality.execution_boundary.provider != "container" {
                    return Err(Error::Intervention(
                        "Capability execution proxy requires a container Reality".into(),
                    ));
                }
                let (program, args) = command
                    .split_first()
                    .ok_or_else(|| Error::InvalidInput("Command is required".into()))?;
                let token = capability::issue_reality_token(&store, &reality)?;
                capability::publish_reality_token(&store, &reality, &token)?;
                let proxy = crate::capability::CapabilityExecutionProxy::new(
                    &store,
                    crate::capability::SecretRedactor::default(),
                )?;
                let artifacts = store
                    .home
                    .join("artifacts")
                    .join(format!("capability-action-{}", uuid::Uuid::new_v4()));
                let result = crate::capability::ToolExecutionProxy::execute(
                    &proxy,
                    &reality,
                    &token,
                    &crate::capability::NormalizedAction::Shell(CommandSpec {
                        program: program.clone(),
                        args: args.to_vec(),
                        environment: EnvironmentMode::Controlled,
                        environment_overrides: Default::default(),
                    }),
                    &artifacts,
                )
                .await?;
                let crate::capability::ActionResult::Process { status, action } = result else {
                    return Err(Error::InvalidInput(
                        "Shell proxy returned a non-process result".into(),
                    ));
                };
                let stdout = String::from_utf8_lossy(&fs::read(&action.stdout.path)?).into_owned();
                let stderr = String::from_utf8_lossy(&fs::read(&action.stderr.path)?).into_owned();
                Ok(Response::Capability {
                    result: serde_json::json!({
                        "reality":id,
                        "status":status,
                        "action":action,
                        "stdout":stdout,
                        "stderr":stderr
                    }),
                })
            }
            RealityCommand::Fork { id } => {
                let _lease = store.lock_reality(id)?;
                let original = store.reality(id)?;
                let reality = if original.execution_boundary.provider == "container" {
                    let mut reality = container_provider(&store, None)?.fork(&original)?;
                    let token = capability::issue_reality_token(&store, &reality)?;
                    capability::publish_reality_token(&store, &reality, &token)?;
                    reality.parent = Some(original.id);
                    store.update_reality(&reality)?;
                    reality
                } else {
                    warning(cli.json)?;
                    provider.fork(&original)?
                };
                Ok(Response::Reality {
                    reality,
                    effects: None,
                })
            }
            RealityCommand::Diff { id } => {
                let _lease = store.lock_reality(id)?;
                let reality = store.reality(id)?;
                let _artifact_capacity =
                    store.reserve_artifact_capacity(crate::dojo::MAX_GIT_DIFF_BYTES as u64, 1)?;
                let patch = if reality.execution_boundary.provider == "container" {
                    container_provider(&store, None)?.diff(&reality)?
                } else {
                    provider.diff(&reality)?
                };
                let path = store
                    .home
                    .join("artifacts")
                    .join(format!("diff-{}.patch", uuid::Uuid::new_v4()));
                fs::write(&path, patch)?;
                Ok(Response::RealityDiff {
                    reality_id: id.clone(),
                    artifact: artifact(&path)?,
                })
            }
            RealityCommand::Discard { id } => {
                let _lease = store.lock_reality(id)?;
                let mut reality = store.reality(id)?;
                crate::effects::EffectManager::new(&store)?.discard_reality(id)?;
                if reality.execution_boundary.provider == "container" {
                    container_provider(&store, None)?.discard(&mut reality)?;
                } else {
                    provider.discard(&mut reality)?;
                }
                Ok(Response::Reality {
                    reality,
                    effects: None,
                })
            }
            RealityCommand::Cleanup => {
                let report = crate::reconciliation::reconcile_ephemeral_realities(&store)?;
                if !report.failed_realities.is_empty() {
                    return Err(Error::Intervention(format!(
                        "Cleanup completed partially; {} orphaned Realities still require inspection: {}",
                        report.failed_realities.len(),
                        report
                            .failed_realities
                            .iter()
                            .map(|failure| format!("{} ({})", failure.reality_id, failure.reason))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )));
                }
                Ok(Response::CleanupCompleted {
                    discarded: report.discarded_realities,
                    skipped_active: report.skipped_active_realities,
                })
            }
        },
        Commands::Execution { command } => match command {
            ExecutionCommand::List => Ok(Response::Executions {
                executions: store.executions()?,
            }),
            ExecutionCommand::Show { id } => Ok(Response::Execution {
                execution: Box::new(store.execution(id)?),
            }),
        },
        Commands::Try(_) => Err(Error::InvalidInput("Experiment dispatch failed".into())),
    }
}
