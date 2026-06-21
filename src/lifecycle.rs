use anyhow::{anyhow, Context, Result};
use chrono::Utc;
use uuid::Uuid;

use crate::domain::{
    CandidatePlan, CollapseDecision, Commitment, CommitmentStatus, Evidence, EvidenceSource,
    ExecutionResult, ExplorationContext, FinalSummary, Hypothesis, LedgerTransition,
    LedgerTransitionKind, OperationStatus, ParticleLedger, ReopenReason, RuntimeConstraint,
    StateDelta, Uncertainty, VerificationPolicy, VerificationResult, VerificationStatus, WaveState,
};
use crate::ledger::TransitionRecord;
use crate::model::WaveExplorer;
use crate::runtime::ParticleRuntime;

pub fn expand(
    input: impl Into<String>,
    context: ExplorationContext,
    explorer: &impl WaveExplorer,
) -> Result<WaveState> {
    let input = input.into();
    let drafts = explorer
        .generate_hypotheses(&input, &context)
        .with_context(|| format!("expand with {} model adapter", explorer.name()))?;

    if drafts.is_empty() {
        return Err(anyhow!("model adapter returned no hypotheses"));
    }

    let mut hypotheses = Vec::with_capacity(drafts.len());
    let mut candidate_plans = Vec::with_capacity(drafts.len());
    let mut uncertainties = Vec::new();

    for draft in drafts {
        let hypothesis = Hypothesis {
            id: Uuid::new_v4(),
            summary: draft.hypothesis_summary,
            rationale: draft.hypothesis_rationale,
            confidence: draft.confidence,
        };
        let plan = CandidatePlan {
            id: Uuid::new_v4(),
            hypothesis_id: hypothesis.id,
            title: draft.plan_title,
            operations: draft.operations,
            expected_evidence: draft.expected_evidence,
            risks: draft.risks,
        };

        hypotheses.push(hypothesis);
        candidate_plans.push(plan);
        uncertainties.extend(
            draft
                .uncertainties
                .into_iter()
                .map(|uncertainty| Uncertainty {
                    id: Uuid::new_v4(),
                    description: uncertainty.description,
                    impact: uncertainty.impact,
                }),
        );
    }

    Ok(WaveState {
        id: Uuid::new_v4(),
        input,
        context,
        hypotheses,
        candidate_plans,
        uncertainties,
        created_at: Utc::now(),
    })
}

pub fn collapse(
    wave_state: &WaveState,
    constraints: &[RuntimeConstraint],
    candidate_id: Option<Uuid>,
) -> Result<CollapseDecision> {
    let selected = match candidate_id {
        Some(id) => wave_state
            .candidate_plans
            .iter()
            .find(|plan| plan.id == id)
            .ok_or_else(|| anyhow!("candidate plan not found: {}", id))?,
        None => wave_state
            .candidate_plans
            .first()
            .ok_or_else(|| anyhow!("wave state has no candidate plans"))?,
    };

    let unresolved_uncertainties = wave_state
        .uncertainties
        .iter()
        .filter(|uncertainty| {
            matches!(
                uncertainty.impact,
                crate::domain::UncertaintyImpact::Medium | crate::domain::UncertaintyImpact::High
            )
        })
        .cloned()
        .collect();

    Ok(CollapseDecision {
        id: Uuid::new_v4(),
        wave_id: wave_state.id,
        selected_candidate_id: selected.id,
        rationale: format!(
            "Selected '{}' under {} runtime constraint(s).",
            selected.title,
            constraints.len()
        ),
        unresolved_uncertainties,
        decided_at: Utc::now(),
    })
}

pub fn commitment_from_decision(
    wave_state: &WaveState,
    decision: CollapseDecision,
    constraints: Vec<RuntimeConstraint>,
) -> Result<Commitment> {
    let candidate_plan = wave_state
        .candidate_plans
        .iter()
        .find(|plan| plan.id == decision.selected_candidate_id)
        .cloned()
        .ok_or_else(|| anyhow!("selected candidate is missing from wave state"))?;

    Ok(Commitment {
        id: Uuid::new_v4(),
        candidate_plan,
        decision,
        constraints,
        status: CommitmentStatus::Proposed,
        committed_at: Utc::now(),
    })
}

pub fn commit(commitment: &Commitment, ledger: &mut ParticleLedger) -> Result<LedgerTransition> {
    let mut committed = commitment.clone();
    committed.status = CommitmentStatus::Committed;
    let evidence = Evidence::new(
        EvidenceSource::RuntimeOutput,
        "Commitment recorded",
        format!("candidate plan: {}", committed.candidate_plan.title),
    );
    let state_delta = StateDelta {
        id: Uuid::new_v4(),
        description: "Wave candidate collapsed into a Particle commitment.".to_owned(),
        before: Some(committed.decision.wave_id.to_string()),
        after: Some(committed.id.to_string()),
        evidence_ids: vec![evidence.id],
    };
    let payload = serde_json::to_value(&committed).context("serialize commitment")?;

    Ok(ledger.record(TransitionRecord {
        kind: LedgerTransitionKind::Committed,
        commitment_id: Some(committed.id),
        operation_id: None,
        summary: format!("Committed {}", committed.candidate_plan.title),
        state_delta: Some(state_delta),
        evidence: vec![evidence],
        payload: Some(payload),
    }))
}

pub fn execute(commitment: &Commitment, runtime: &ParticleRuntime) -> ExecutionResult {
    runtime.execute_commitment(commitment)
}

pub fn verify(
    execution_result: &ExecutionResult,
    policy: &VerificationPolicy,
) -> VerificationResult {
    let mut evidence: Vec<Evidence> = execution_result
        .outcomes
        .iter()
        .flat_map(|outcome| outcome.evidence.clone())
        .collect();

    let failing_outcomes: Vec<_> = execution_result
        .outcomes
        .iter()
        .filter(|outcome| match outcome.status {
            OperationStatus::Completed => false,
            OperationStatus::Simulated => !policy.allow_simulated,
            OperationStatus::Denied | OperationStatus::Failed => true,
        })
        .collect();

    let successful_outcomes = execution_result
        .outcomes
        .iter()
        .filter(|outcome| {
            outcome.status == OperationStatus::Completed
                || (policy.allow_simulated && outcome.status == OperationStatus::Simulated)
        })
        .count();

    let passed = if policy.require_all_operations_successful {
        failing_outcomes.is_empty()
    } else {
        successful_outcomes > 0
    };

    let message = if passed {
        format!(
            "Verification passed for {} operation(s).",
            execution_result.outcomes.len()
        )
    } else {
        format!(
            "Verification failed for {} operation(s).",
            failing_outcomes.len()
        )
    };

    evidence.push(Evidence::new(
        EvidenceSource::Verification,
        if passed {
            "Verification passed"
        } else {
            "Verification failed"
        },
        &message,
    ));

    VerificationResult {
        id: Uuid::new_v4(),
        commitment_id: Some(execution_result.commitment_id),
        status: if passed {
            VerificationStatus::Passed
        } else {
            VerificationStatus::Failed
        },
        evidence,
        checked_at: Utc::now(),
        message,
    }
}

pub fn reopen(reason: ReopenReason, prior_state: &WaveState) -> WaveState {
    let mut reopened = prior_state.clone();
    reopened.id = Uuid::new_v4();
    reopened.created_at = Utc::now();
    reopened
        .context
        .notes
        .push(format!("Reopened: {}", reason.message));
    reopened.uncertainties.push(Uncertainty {
        id: Uuid::new_v4(),
        description: reason.message,
        impact: crate::domain::UncertaintyImpact::High,
    });
    reopened
}

pub fn finalize(ledger: &ParticleLedger) -> FinalSummary {
    let summary = ledger.summarize_current_state();
    let status = summary
        .latest_verification_status
        .unwrap_or(VerificationStatus::Pending);
    FinalSummary {
        ledger_id: ledger.id,
        transition_count: summary.transition_count,
        evidence_count: summary.evidence_count,
        status,
        message: match status {
            VerificationStatus::Passed => {
                "Finalized with passing verification evidence.".to_owned()
            }
            VerificationStatus::Failed => {
                "Finalized with failing verification evidence.".to_owned()
            }
            VerificationStatus::Reopened => "Finalized after reopening.".to_owned(),
            VerificationStatus::Pending => "Finalized without verification evidence.".to_owned(),
        },
    }
}

pub fn record_expansion(
    wave_state: &WaveState,
    ledger: &mut ParticleLedger,
) -> Result<LedgerTransition> {
    let evidence = Evidence::new(
        EvidenceSource::Model,
        "Wave expansion produced candidate plans",
        format!(
            "{} hypotheses, {} candidate plans",
            wave_state.hypotheses.len(),
            wave_state.candidate_plans.len()
        ),
    );
    let payload = serde_json::to_value(wave_state).context("serialize wave state")?;
    Ok(ledger.record(TransitionRecord {
        kind: LedgerTransitionKind::Expanded,
        commitment_id: None,
        operation_id: None,
        summary: "Expanded task into Wave State".to_owned(),
        state_delta: None,
        evidence: vec![evidence],
        payload: Some(payload),
    }))
}

pub fn record_collapse(
    decision: &CollapseDecision,
    ledger: &mut ParticleLedger,
) -> Result<LedgerTransition> {
    let evidence = Evidence::new(
        EvidenceSource::RuntimeOutput,
        "Collapse decision recorded",
        &decision.rationale,
    );
    let payload = serde_json::to_value(decision).context("serialize collapse decision")?;
    Ok(ledger.record(TransitionRecord {
        kind: LedgerTransitionKind::Collapsed,
        commitment_id: None,
        operation_id: None,
        summary: "Collapsed Wave State into a selected candidate".to_owned(),
        state_delta: None,
        evidence: vec![evidence],
        payload: Some(payload),
    }))
}

pub fn record_execution(
    execution_result: &ExecutionResult,
    ledger: &mut ParticleLedger,
) -> Result<LedgerTransition> {
    let evidence = execution_result
        .outcomes
        .iter()
        .flat_map(|outcome| outcome.evidence.clone())
        .collect();
    let payload = serde_json::to_value(execution_result).context("serialize execution result")?;
    Ok(ledger.record(TransitionRecord {
        kind: LedgerTransitionKind::Executed,
        commitment_id: Some(execution_result.commitment_id),
        operation_id: None,
        summary: format!("Executed {} operation(s)", execution_result.outcomes.len()),
        state_delta: None,
        evidence,
        payload: Some(payload),
    }))
}

pub fn record_verification(
    verification_result: &VerificationResult,
    ledger: &mut ParticleLedger,
) -> Result<LedgerTransition> {
    let payload =
        serde_json::to_value(verification_result).context("serialize verification result")?;
    Ok(ledger.record(TransitionRecord {
        kind: LedgerTransitionKind::Verified,
        commitment_id: verification_result.commitment_id,
        operation_id: None,
        summary: verification_result.message.clone(),
        state_delta: None,
        evidence: verification_result.evidence.clone(),
        payload: Some(payload),
    }))
}

pub fn record_reopen(
    wave_state: &WaveState,
    reason: &ReopenReason,
    ledger: &mut ParticleLedger,
) -> Result<LedgerTransition> {
    let payload = serde_json::to_value(wave_state).context("serialize reopened wave state")?;
    Ok(ledger.record(TransitionRecord {
        kind: LedgerTransitionKind::Reopened,
        commitment_id: None,
        operation_id: None,
        summary: format!("Reopened Wave State: {}", reason.message),
        state_delta: None,
        evidence: reason.evidence.clone(),
        payload: Some(payload),
    }))
}

pub fn record_finalize(
    summary: &FinalSummary,
    ledger: &mut ParticleLedger,
) -> Result<LedgerTransition> {
    let payload = serde_json::to_value(summary).context("serialize final summary")?;
    Ok(ledger.record(TransitionRecord {
        kind: LedgerTransitionKind::Finalized,
        commitment_id: None,
        operation_id: None,
        summary: summary.message.clone(),
        state_delta: None,
        evidence: Vec::new(),
        payload: Some(payload),
    }))
}
