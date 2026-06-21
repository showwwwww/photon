use photon::domain::ExplorationContext;
use photon::lifecycle;
use photon::model::MockModelAdapter;

#[test]
fn mock_model_expansion_produces_candidate_plans() {
    let explorer = MockModelAdapter;
    let wave = lifecycle::expand(
        "make Wave and Particle states visible",
        ExplorationContext::default(),
        &explorer,
    )
    .unwrap();

    assert_eq!(wave.hypotheses.len(), 2);
    assert_eq!(wave.candidate_plans.len(), 2);
    assert!(wave
        .candidate_plans
        .iter()
        .all(|plan| !plan.operations.is_empty()));
}
