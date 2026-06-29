use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};

use crate::domain::{Confidence, ExplorationContext, Operation, UncertaintyImpact};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelExpansion {
    pub hypothesis_summary: String,
    pub hypothesis_rationale: String,
    pub confidence: Confidence,
    pub plan_title: String,
    pub operations: Vec<Operation>,
    pub expected_evidence: Vec<String>,
    pub risks: Vec<String>,
    pub uncertainties: Vec<ModelUncertainty>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelUncertainty {
    pub description: String,
    pub impact: UncertaintyImpact,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum ModelExpansionResponse {
    One(ModelExpansion),
    Many(Vec<ModelExpansion>),
    Wrapped { expansions: Vec<ModelExpansion> },
}

pub trait WaveExplorer {
    fn name(&self) -> &str;
    fn generate_hypotheses(
        &self,
        input: &str,
        context: &ExplorationContext,
    ) -> Result<Vec<ModelExpansion>>;
}

#[derive(Debug, Clone, Default)]
pub struct MockModelAdapter;

impl WaveExplorer for MockModelAdapter {
    fn name(&self) -> &str {
        "mock"
    }

    fn generate_hypotheses(
        &self,
        input: &str,
        context: &ExplorationContext,
    ) -> Result<Vec<ModelExpansion>> {
        let context_note = context
            .notes
            .first()
            .cloned()
            .unwrap_or_else(|| "No context note supplied.".to_owned());

        Ok(vec![
            ModelExpansion {
                hypothesis_summary: "Start with a ledgered, reversible observation.".to_owned(),
                hypothesis_rationale: format!(
                    "A first Particle transition should capture intent before mutating files. Context: {}",
                    context_note
                ),
                confidence: Confidence::High,
                plan_title: "Record task intent as evidence".to_owned(),
                operations: vec![Operation::RecordEvidence {
                    label: "task_intent".to_owned(),
                    content: input.to_owned(),
                }],
                expected_evidence: vec![
                    "A Particle ledger transition records the task intent.".to_owned(),
                    "Verification can pass without filesystem mutation.".to_owned(),
                ],
                risks: vec!["This demo plan does not edit project files.".to_owned()],
                uncertainties: vec![ModelUncertainty {
                    description: "The mock adapter cannot infer repository-specific edits.".to_owned(),
                    impact: UncertaintyImpact::Medium,
                }],
            },
            ModelExpansion {
                hypothesis_summary: "Prepare an implementation check without executing it.".to_owned(),
                hypothesis_rationale:
                    "Commands are useful evidence, but the runtime must authorize them first."
                        .to_owned(),
                confidence: Confidence::Medium,
                plan_title: "Dry-run a verification command".to_owned(),
                operations: vec![Operation::RunCommand {
                    program: "cargo".to_owned(),
                    args: vec!["test".to_owned()],
                }],
                expected_evidence: vec![
                    "The runtime records whether the command was denied, simulated, or run."
                        .to_owned(),
                ],
                risks: vec![
                    "The safe runtime denies commands unless they are explicitly allowlisted."
                        .to_owned(),
                ],
                uncertainties: vec![ModelUncertainty {
                    description: "The correct verification command depends on the repository."
                        .to_owned(),
                    impact: UncertaintyImpact::Low,
                }],
            },
        ])
    }
}

#[derive(Debug, Clone)]
pub struct DeepSeekModelAdapter {
    api_key: Option<String>,
    endpoint: String,
    model: String,
    fallback: MockModelAdapter,
}

impl DeepSeekModelAdapter {
    pub fn offline_mock() -> Self {
        Self {
            api_key: None,
            endpoint: "https://api.deepseek.com/chat/completions".to_owned(),
            model: "deepseek-reasoner".to_owned(),
            fallback: MockModelAdapter,
        }
    }

    pub fn from_env() -> Self {
        Self {
            api_key: std::env::var("DEEPSEEK_API_KEY")
                .ok()
                .filter(|key| !key.is_empty()),
            endpoint: std::env::var("DEEPSEEK_API_ENDPOINT")
                .unwrap_or_else(|_| "https://api.deepseek.com/chat/completions".to_owned()),
            model: std::env::var("DEEPSEEK_MODEL")
                .unwrap_or_else(|_| "deepseek-reasoner".to_owned()),
            fallback: MockModelAdapter,
        }
    }

    pub fn is_configured(&self) -> bool {
        self.api_key.is_some()
    }

    pub fn parse_expansion_response(output: &str) -> Result<Vec<ModelExpansion>> {
        let json = extract_json(output);
        let parsed = serde_json::from_str::<ModelExpansionResponse>(json).with_context(|| {
            format!(
                "DeepSeek Wave expansion output was not valid Photon JSON schema: {}",
                output.chars().take(240).collect::<String>()
            )
        })?;

        let expansions = match parsed {
            ModelExpansionResponse::One(expansion) => vec![expansion],
            ModelExpansionResponse::Many(expansions)
            | ModelExpansionResponse::Wrapped { expansions } => expansions,
        };

        if expansions.is_empty() {
            return Err(anyhow!(
                "DeepSeek Wave expansion output contained no candidate expansions"
            ));
        }

        Ok(expansions)
    }

    pub fn complete(&self, prompt: &str) -> Result<String> {
        if self.api_key.is_none() {
            return Ok(format!(
                "[mock-deepseek] No DEEPSEEK_API_KEY configured. Prompt received: {}",
                prompt
            ));
        }
        self.complete_live(prompt)
    }

    #[cfg(feature = "deepseek-http")]
    fn complete_live(&self, prompt: &str) -> Result<String> {
        use anyhow::Context as _;

        let api_key = self
            .api_key
            .as_ref()
            .context("DEEPSEEK_API_KEY is not configured")?;

        let body = serde_json::json!({
            "model": self.model,
            "messages": [
                {
                    "role": "system",
                    "content": "You are Photon's Wave exploration layer. Return only JSON matching the requested schema. Do not include prose or Markdown."
                },
                {
                    "role": "user",
                    "content": prompt
                }
            ],
            "temperature": 0.2
        });

        let response: serde_json::Value = reqwest::blocking::Client::new()
            .post(&self.endpoint)
            .bearer_auth(api_key)
            .json(&body)
            .send()
            .context("send DeepSeek request")?
            .error_for_status()
            .context("DeepSeek returned an error status")?
            .json()
            .context("parse DeepSeek response")?;

        response["choices"][0]["message"]["content"]
            .as_str()
            .map(str::to_owned)
            .context("DeepSeek response did not include choices[0].message.content")
    }

    #[cfg(not(feature = "deepseek-http"))]
    fn complete_live(&self, prompt: &str) -> Result<String> {
        Ok(format!(
            "[mock-deepseek] DEEPSEEK_API_KEY is set for model {} at {}, but this binary was built without the deepseek-http feature. Prompt received: {}",
            self.model, self.endpoint, prompt
        ))
    }
}

impl Default for DeepSeekModelAdapter {
    fn default() -> Self {
        Self::from_env()
    }
}

impl WaveExplorer for DeepSeekModelAdapter {
    fn name(&self) -> &str {
        if self.is_configured() {
            "deepseek"
        } else {
            self.fallback.name()
        }
    }

    fn generate_hypotheses(
        &self,
        input: &str,
        context: &ExplorationContext,
    ) -> Result<Vec<ModelExpansion>> {
        if !self.is_configured() {
            return self.fallback.generate_hypotheses(input, context);
        }

        let prompt = deepseek_wave_prompt(input, context);
        let completion = self.complete(&prompt)?;
        Self::parse_expansion_response(&completion)
    }
}

fn deepseek_wave_prompt(input: &str, context: &ExplorationContext) -> String {
    format!(
        r#"Task:
{input}

Context notes:
{notes:#?}

Return JSON for one or more Photon Wave candidate expansions. Return either a single object, an array of objects, or {{"expansions":[...]}}.

Each expansion must match this schema:
{{
  "hypothesis_summary": "short summary",
  "hypothesis_rationale": "why this candidate is plausible",
  "confidence": "Low" | "Medium" | "High",
  "plan_title": "short plan title",
  "operations": [
    {{"kind":"RecordEvidence","data":{{"label":"task_intent","content":"..."}}}},
    {{"kind":"ReadFile","data":{{"path":"README.md"}}}},
    {{"kind":"GitDiff"}},
    {{"kind":"RunCommand","data":{{"program":"cargo","args":["test"]}}}},
    {{"kind":"ApplyPatch","data":{{"patch":"unified diff text"}}}}
  ],
  "expected_evidence": ["evidence Photon should capture"],
  "risks": ["risk or limitation"],
  "uncertainties": [
    {{"description":"unknown to resolve","impact":"Low" | "Medium" | "High"}}
  ]
}}

Safety rules:
- The model only proposes Wave candidates.
- Do not claim files were changed.
- Prefer RecordEvidence, ReadFile, GitDiff, and verification commands unless a patch is necessary.
- Runtime policy will decide whether any Particle operation may execute.
- Return only JSON.
"#,
        notes = context.notes
    )
}

fn extract_json(output: &str) -> &str {
    let trimmed = output.trim();
    if let Some(start) = trimmed.find("```json") {
        let after_fence = &trimmed[start + "```json".len()..];
        if let Some(end) = after_fence.find("```") {
            return after_fence[..end].trim();
        }
    }
    if let Some(start) = trimmed.find("```") {
        let after_fence = &trimmed[start + "```".len()..];
        if let Some(end) = after_fence.find("```") {
            return after_fence[..end].trim();
        }
    }
    trimmed
}
