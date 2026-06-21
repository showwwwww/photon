use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use chrono::Utc;
use uuid::Uuid;

use crate::domain::{
    Evidence, LedgerSummary, LedgerTransition, LedgerTransitionKind, ParticleLedger, StateDelta,
    VerificationResult,
};

#[derive(Debug, Clone)]
pub struct TransitionRecord {
    pub kind: LedgerTransitionKind,
    pub commitment_id: Option<Uuid>,
    pub operation_id: Option<Uuid>,
    pub summary: String,
    pub state_delta: Option<StateDelta>,
    pub evidence: Vec<Evidence>,
    pub payload: Option<serde_json::Value>,
}

impl TransitionRecord {
    pub fn new(kind: LedgerTransitionKind, summary: impl Into<String>) -> Self {
        Self {
            kind,
            commitment_id: None,
            operation_id: None,
            summary: summary.into(),
            state_delta: None,
            evidence: Vec::new(),
            payload: None,
        }
    }
}

impl ParticleLedger {
    pub fn new() -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            transitions: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn append_transition(&mut self, transition: LedgerTransition) -> Uuid {
        let id = transition.id;
        self.updated_at = Utc::now();
        self.transitions.push(transition);
        id
    }

    pub fn record(&mut self, record: TransitionRecord) -> LedgerTransition {
        let transition = LedgerTransition {
            id: Uuid::new_v4(),
            kind: record.kind,
            commitment_id: record.commitment_id,
            operation_id: record.operation_id,
            summary: record.summary,
            state_delta: record.state_delta,
            evidence: record.evidence,
            payload: record.payload,
            timestamp: Utc::now(),
        };
        self.append_transition(transition.clone());
        transition
    }

    pub fn list_transitions(&self) -> &[LedgerTransition] {
        &self.transitions
    }

    pub fn get_transition(&self, id: Uuid) -> Option<&LedgerTransition> {
        self.transitions
            .iter()
            .find(|transition| transition.id == id)
    }

    pub fn to_json_pretty(&self) -> Result<String> {
        serde_json::to_string_pretty(self).context("serialize particle ledger")
    }

    pub fn from_json_str(input: &str) -> Result<Self> {
        serde_json::from_str(input).context("parse particle ledger")
    }

    pub fn load_from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let input =
            fs::read_to_string(path).with_context(|| format!("read ledger {}", path.display()))?;
        Self::from_json_str(&input)
    }

    pub fn load_or_new(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if path.exists() {
            Self::load_from_path(path)
        } else {
            Ok(Self::new())
        }
    }

    pub fn save_to_path(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .with_context(|| format!("create ledger directory {}", parent.display()))?;
            }
        }
        fs::write(path, self.to_json_pretty()?)
            .with_context(|| format!("write ledger {}", path.display()))
    }

    pub fn summarize_current_state(&self) -> LedgerSummary {
        let evidence_count = self
            .transitions
            .iter()
            .map(|transition| transition.evidence.len())
            .sum();

        let latest_verification_status = self
            .transitions
            .iter()
            .rev()
            .filter_map(|transition| transition.payload.as_ref())
            .find_map(|payload| serde_json::from_value::<VerificationResult>(payload.clone()).ok())
            .map(|result| result.status);

        LedgerSummary {
            ledger_id: self.id,
            transition_count: self.transitions.len(),
            evidence_count,
            latest_transition: self.transitions.last().map(|transition| transition.kind),
            latest_verification_status,
            updated_at: self.updated_at,
        }
    }
}

impl Default for ParticleLedger {
    fn default() -> Self {
        Self::new()
    }
}
