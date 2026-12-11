//! The model agent runs use (`ANTHROPIC_API_KEY`, `AI_MODEL`, `ANTHROPIC_API_URL`).
//!
//! Owns: `ModelConfig`, `DEFAULT_MODEL`. Must not: call the model (see `ai`).

/// The model agents run on.
#[derive(Clone)]
pub struct ModelConfig {
    pub api_key: String,
    /// `https://api.anthropic.com`, or a stand-in.
    pub api_url: String,
    pub model: String,
}

/// The model asked for unless `AI_MODEL` says otherwise.
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";

impl std::fmt::Debug for ModelConfig {
    /// Without the key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelConfig")
            .field("api_url", &self.api_url)
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl ModelConfig {
    pub(super) fn read(var: &impl Fn(&str) -> Option<String>) -> Option<ModelConfig> {
        var("ANTHROPIC_API_KEY").map(|api_key| ModelConfig {
            api_key,
            api_url: var("ANTHROPIC_API_URL")
                .unwrap_or_else(|| "https://api.anthropic.com".into())
                .trim_end_matches('/')
                .to_string(),
            model: var("AI_MODEL").unwrap_or_else(|| DEFAULT_MODEL.into()),
        })
    }
}
