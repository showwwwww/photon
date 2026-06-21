use anyhow::Result;

use crate::domain::{Confidence, ExplorationContext, Operation, UncertaintyImpact};

#[derive(Debug, Clone)]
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

#[derive(Debug, Clone)]
pub struct ModelUncertainty {
    pub description: String,
    pub impact: UncertaintyImpact,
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
                    "content": "You are the Wave exploration layer. Return concise implementation hypotheses."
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

        let prompt = format!(
            "Task: {}\nContext notes: {:?}\nGenerate one concise implementation hypothesis.",
            input, context.notes
        );
        let completion = self.complete(&prompt)?;

        Ok(vec![ModelExpansion {
            hypothesis_summary: "DeepSeek exploration response".to_owned(),
            hypothesis_rationale: completion,
            confidence: Confidence::Medium,
            plan_title: "Record DeepSeek exploration as evidence".to_owned(),
            operations: vec![Operation::RecordEvidence {
                label: "deepseek_exploration".to_owned(),
                content: input.to_owned(),
            }],
            expected_evidence: vec!["The model response is recorded as Wave evidence.".to_owned()],
            risks: vec![
                "Live model output is exploratory and still requires Particle verification."
                    .to_owned(),
            ],
            uncertainties: vec![ModelUncertainty {
                description: "DeepSeek output is not parsed into executable file edits yet."
                    .to_owned(),
                impact: UncertaintyImpact::Medium,
            }],
        }])
    }
}
