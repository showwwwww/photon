use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExplorationContext {
    pub notes: Vec<String>,
}

impl ExplorationContext {
    pub fn new(notes: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            notes: notes.into_iter().map(Into::into).collect(),
        }
    }
}

impl Default for ExplorationContext {
    fn default() -> Self {
        Self::new(["No external context was provided."])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WaveState {
    pub id: Uuid,
    pub input: String,
    pub context: ExplorationContext,
    pub hypotheses: Vec<Hypothesis>,
    pub candidate_plans: Vec<CandidatePlan>,
    pub uncertainties: Vec<Uncertainty>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Hypothesis {
    pub id: Uuid,
    pub summary: String,
    pub rationale: String,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CandidatePlan {
    pub id: Uuid,
    pub hypothesis_id: Uuid,
    pub title: String,
    pub operations: Vec<Operation>,
    pub expected_evidence: Vec<String>,
    pub risks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Uncertainty {
    pub id: Uuid,
    pub description: String,
    pub impact: UncertaintyImpact,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum UncertaintyImpact {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CollapseDecision {
    pub id: Uuid,
    pub wave_id: Uuid,
    pub selected_candidate_id: Uuid,
    pub rationale: String,
    pub unresolved_uncertainties: Vec<Uncertainty>,
    pub decided_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Commitment {
    pub id: Uuid,
    pub candidate_plan: CandidatePlan,
    pub decision: CollapseDecision,
    pub constraints: Vec<RuntimeConstraint>,
    pub status: CommitmentStatus,
    pub committed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CommitmentStatus {
    Proposed,
    Committed,
    Executed,
    Verified,
    Reopened,
    Finalized,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "data")]
pub enum Operation {
    ReadFile { path: String },
    WriteFile { path: String, contents: String },
    ApplyPatch { patch: String },
    RunCommand { program: String, args: Vec<String> },
    GitDiff,
    RecordEvidence { label: String, content: String },
}

impl Operation {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Operation::ReadFile { .. } => "ReadFile",
            Operation::WriteFile { .. } => "WriteFile",
            Operation::ApplyPatch { .. } => "ApplyPatch",
            Operation::RunCommand { .. } => "RunCommand",
            Operation::GitDiff => "GitDiff",
            Operation::RecordEvidence { .. } => "RecordEvidence",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", content = "data")]
pub enum RuntimeConstraint {
    ReadOnlyByDefault,
    DryRun,
    AllowWritePath { path: String },
    AllowCommand { program: String },
    RequireVerification,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Evidence {
    pub id: Uuid,
    pub source: EvidenceSource,
    pub summary: String,
    pub details: String,
    pub captured_at: DateTime<Utc>,
}

impl Evidence {
    pub fn new(
        source: EvidenceSource,
        summary: impl Into<String>,
        details: impl Into<String>,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            source,
            summary: summary.into(),
            details: details.into(),
            captured_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EvidenceSource {
    RuntimeOutput,
    FileSnapshot,
    GitDiff,
    Verification,
    Model,
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationPolicy {
    pub require_all_operations_successful: bool,
    pub allow_simulated: bool,
}

impl Default for VerificationPolicy {
    fn default() -> Self {
        Self {
            require_all_operations_successful: true,
            allow_simulated: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct VerificationResult {
    pub id: Uuid,
    pub commitment_id: Option<Uuid>,
    pub status: VerificationStatus,
    pub evidence: Vec<Evidence>,
    pub checked_at: DateTime<Utc>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum VerificationStatus {
    Pending,
    Passed,
    Failed,
    Reopened,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StateDelta {
    pub id: Uuid,
    pub description: String,
    pub before: Option<String>,
    pub after: Option<String>,
    pub evidence_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OperationOutcome {
    pub id: Uuid,
    pub operation: Operation,
    pub status: OperationStatus,
    pub output: Option<String>,
    pub error: Option<String>,
    pub evidence: Vec<Evidence>,
    pub before: Option<String>,
    pub after: Option<String>,
    pub timestamp: DateTime<Utc>,
    pub verification_status: Option<VerificationStatus>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum OperationStatus {
    Simulated,
    Completed,
    Denied,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ExecutionResult {
    pub commitment_id: Uuid,
    pub outcomes: Vec<OperationOutcome>,
    pub completed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReopenReason {
    pub message: String,
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ParticleLedger {
    pub id: Uuid,
    pub transitions: Vec<LedgerTransition>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LedgerTransition {
    pub id: Uuid,
    pub kind: LedgerTransitionKind,
    pub commitment_id: Option<Uuid>,
    pub operation_id: Option<Uuid>,
    pub summary: String,
    pub state_delta: Option<StateDelta>,
    pub evidence: Vec<Evidence>,
    pub payload: Option<serde_json::Value>,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum LedgerTransitionKind {
    Expanded,
    Collapsed,
    Committed,
    Executed,
    Verified,
    Reopened,
    Finalized,
    EvidenceRecorded,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct LedgerSummary {
    pub ledger_id: Uuid,
    pub transition_count: usize,
    pub evidence_count: usize,
    pub latest_transition: Option<LedgerTransitionKind>,
    pub latest_verification_status: Option<VerificationStatus>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct FinalSummary {
    pub ledger_id: Uuid,
    pub transition_count: usize,
    pub evidence_count: usize,
    pub status: VerificationStatus,
    pub message: String,
}
