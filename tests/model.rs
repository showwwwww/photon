use photon::domain::{Confidence, ExplorationContext, Operation, UncertaintyImpact};
use photon::lifecycle;
use photon::model::{DeepSeekModelAdapter, MockModelAdapter, WaveExplorer};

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

#[test]
fn deepseek_valid_json_parses_into_model_expansion() {
    let output = r#"
{
  "hypothesis_summary": "Inspect before editing",
  "hypothesis_rationale": "The runtime should gather evidence before committing.",
  "confidence": "High",
  "plan_title": "Read the README",
  "operations": [
    {"kind":"ReadFile","data":{"path":"README.md"}},
    {"kind":"RecordEvidence","data":{"label":"intent","content":"inspect first"}}
  ],
  "expected_evidence": ["README snapshot"],
  "risks": ["May need a follow-up patch"],
  "uncertainties": [
    {"description":"Exact target file is unknown","impact":"Medium"}
  ]
}
"#;

    let expansions = DeepSeekModelAdapter::parse_expansion_response(output).unwrap();
    assert_eq!(expansions.len(), 1);
    assert_eq!(expansions[0].hypothesis_summary, "Inspect before editing");
    assert_eq!(expansions[0].confidence, Confidence::High);
    assert!(matches!(
        expansions[0].operations[0],
        Operation::ReadFile { ref path } if path == "README.md"
    ));
    assert_eq!(
        expansions[0].uncertainties[0].impact,
        UncertaintyImpact::Medium
    );
}

#[test]
fn deepseek_invalid_json_returns_clear_error() {
    let error = DeepSeekModelAdapter::parse_expansion_response("not json at all").unwrap_err();
    assert!(
        error
            .to_string()
            .contains("DeepSeek Wave expansion output was not valid Photon JSON schema"),
        "{error}"
    );
}

#[test]
fn deepseek_without_api_key_uses_mock_mode() {
    let explorer = DeepSeekModelAdapter::offline_mock();
    assert_eq!(explorer.name(), "mock");

    let expansions = explorer
        .generate_hypotheses("offline task", &ExplorationContext::default())
        .unwrap();

    assert_eq!(expansions.len(), 2);
    assert_eq!(expansions[0].plan_title, "Record task intent as evidence");
}
