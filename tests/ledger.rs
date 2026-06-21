use photon::domain::{
    Evidence, EvidenceSource, LedgerTransitionKind, ParticleLedger, VerificationStatus,
};
use photon::ledger::TransitionRecord;

#[test]
fn ledger_appends_serializes_loads_and_summarizes() {
    let mut ledger = ParticleLedger::new();
    let evidence = Evidence::new(EvidenceSource::Manual, "test evidence", "details");
    let transition = ledger.record(TransitionRecord {
        kind: LedgerTransitionKind::EvidenceRecorded,
        commitment_id: None,
        operation_id: None,
        summary: "recorded evidence".to_owned(),
        state_delta: None,
        evidence: vec![evidence],
        payload: None,
    });

    assert!(ledger.get_transition(transition.id).is_some());

    let json = ledger.to_json_pretty().unwrap();
    let loaded = ParticleLedger::from_json_str(&json).unwrap();
    assert_eq!(loaded.transitions.len(), 1);
    assert_eq!(
        loaded.get_transition(transition.id).unwrap().summary,
        "recorded evidence"
    );

    let summary = loaded.summarize_current_state();
    assert_eq!(summary.transition_count, 1);
    assert_eq!(summary.evidence_count, 1);
    assert_eq!(
        summary.latest_transition,
        Some(LedgerTransitionKind::EvidenceRecorded)
    );
    assert_eq!(
        summary.latest_verification_status,
        None::<VerificationStatus>
    );
}

#[test]
fn ledger_saves_and_loads_json_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("ledger.json");
    let mut ledger = ParticleLedger::new();
    ledger.record(TransitionRecord::new(
        LedgerTransitionKind::Expanded,
        "expanded",
    ));

    ledger.save_to_path(&path).unwrap();
    let loaded = ParticleLedger::load_from_path(&path).unwrap();
    assert_eq!(loaded.transitions.len(), 1);
}
