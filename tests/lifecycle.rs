use photon::domain::{
    CommitmentStatus, ExplorationContext, LedgerTransitionKind, ParticleLedger, ReopenReason,
    RuntimeConstraint, VerificationPolicy, VerificationStatus,
};
use photon::lifecycle;
use photon::model::MockModelAdapter;
use photon::runtime::ParticleRuntime;

#[test]
fn lifecycle_records_successful_demo_path() {
    let explorer = MockModelAdapter;
    let wave = lifecycle::expand(
        "record the task intent",
        ExplorationContext::default(),
        &explorer,
    )
    .unwrap();
    assert_eq!(wave.hypotheses.len(), 2);
    assert_eq!(wave.candidate_plans.len(), 2);

    let constraints = vec![
        RuntimeConstraint::ReadOnlyByDefault,
        RuntimeConstraint::DryRun,
        RuntimeConstraint::RequireVerification,
    ];
    let decision = lifecycle::collapse(&wave, &constraints, None).unwrap();
    let commitment =
        lifecycle::commitment_from_decision(&wave, decision.clone(), constraints).unwrap();
    assert_eq!(commitment.status, CommitmentStatus::Proposed);

    let mut ledger = ParticleLedger::new();
    lifecycle::record_expansion(&wave, &mut ledger).unwrap();
    lifecycle::record_collapse(&decision, &mut ledger).unwrap();
    lifecycle::commit(&commitment, &mut ledger).unwrap();

    let runtime = ParticleRuntime::new(tempfile::tempdir().unwrap().path());
    let execution = lifecycle::execute(&commitment, &runtime);
    assert_eq!(execution.outcomes.len(), 1);
    lifecycle::record_execution(&execution, &mut ledger).unwrap();

    let verification = lifecycle::verify(&execution, &VerificationPolicy::default());
    assert_eq!(verification.status, VerificationStatus::Passed);
    lifecycle::record_verification(&verification, &mut ledger).unwrap();

    let final_summary = lifecycle::finalize(&ledger);
    assert_eq!(final_summary.status, VerificationStatus::Passed);
    lifecycle::record_finalize(&final_summary, &mut ledger).unwrap();

    let summary = ledger.summarize_current_state();
    assert_eq!(summary.transition_count, 6);
    assert_eq!(
        summary.latest_transition,
        Some(LedgerTransitionKind::Finalized)
    );
}

#[test]
fn verification_failure_reopens_wave_state() {
    let explorer = MockModelAdapter;
    let wave = lifecycle::expand(
        "run a denied command",
        ExplorationContext::default(),
        &explorer,
    )
    .unwrap();
    let denied_candidate = wave.candidate_plans[1].id;
    let constraints = vec![
        RuntimeConstraint::ReadOnlyByDefault,
        RuntimeConstraint::DryRun,
        RuntimeConstraint::RequireVerification,
    ];
    let decision = lifecycle::collapse(&wave, &constraints, Some(denied_candidate)).unwrap();
    let commitment = lifecycle::commitment_from_decision(&wave, decision, constraints).unwrap();

    let runtime = ParticleRuntime::new(tempfile::tempdir().unwrap().path());
    let execution = lifecycle::execute(&commitment, &runtime);
    let verification = lifecycle::verify(&execution, &VerificationPolicy::default());
    assert_eq!(verification.status, VerificationStatus::Failed);

    let reopened = lifecycle::reopen(
        ReopenReason {
            message: verification.message.clone(),
            evidence: verification.evidence.clone(),
        },
        &wave,
    );
    assert_ne!(reopened.id, wave.id);
    assert!(reopened.uncertainties.len() > wave.uncertainties.len());
    assert!(reopened
        .context
        .notes
        .iter()
        .any(|note| note.contains("Reopened")));
}
