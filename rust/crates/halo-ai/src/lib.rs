//! The user's own AI keys, set up once in Halo and used by the notch and Halo notes.
//!
//! - [`Setup`]: what the user chose, in `%APPDATA%\Halo\ai.json`. Halo writes it, both read it.
//! - [`Models`]: the lists the providers gave, in `%APPDATA%\Halo\ai-models.json`.
//! - [`Request`]: what to send. The apps send it themselves, and must not follow redirects: a key
//!   goes to its own provider only.
//! - [`Answer`]: reads a streamed answer.
//!
//! The addresses come from each provider's documentation.
mod answer;
mod files;
mod list;
#[cfg(feature = "mock")]
pub mod mock;
mod request;
mod secret;

pub use answer::{Answer, Problem, problem};
pub use files::{Account, Setup, folder};
pub use list::{Listed, Model, Models, now};
pub use request::{Ask, Request, address, chat, check, models, more_models};

use serde::{Deserialize, Serialize};

/// Who answers. The names of the first four are also those of saved conversations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Provider {
    OpenRouter,
    OpenAi,
    Claude,
    DeepSeek,
    Gemini,
    Mistral,
    Groq,
    Xai,
    Together,
    Fireworks,
    Perplexity,
    Cohere,
    Ollama,
    LmStudio,
    Custom,
}

/// Every provider, in the order they are shown.
pub const PROVIDERS: [Provider; 15] = [
    Provider::OpenRouter,
    Provider::OpenAi,
    Provider::Claude,
    Provider::DeepSeek,
    Provider::Gemini,
    Provider::Mistral,
    Provider::Groq,
    Provider::Xai,
    Provider::Together,
    Provider::Fireworks,
    Provider::Perplexity,
    Provider::Cohere,
    Provider::Ollama,
    Provider::LmStudio,
    Provider::Custom,
];

impl Provider {
    /// The name in the files.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenRouter => "OpenRouter",
            Self::OpenAi => "OpenAI",
            Self::Claude => "Claude",
            Self::DeepSeek => "DeepSeek",
            Self::Gemini => "Gemini",
            Self::Mistral => "Mistral",
            Self::Groq => "Groq",
            Self::Xai => "xAI",
            Self::Together => "Together",
            Self::Fireworks => "Fireworks",
            Self::Perplexity => "Perplexity",
            Self::Cohere => "Cohere",
            Self::Ollama => "Ollama",
            Self::LmStudio => "LM Studio",
            Self::Custom => "Custom",
        }
    }

    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        let name = name.trim();
        PROVIDERS.into_iter().find(|p| p.as_str() == name)
    }

    /// The name shown to the user. `Custom` has a translated one.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Claude => "Anthropic (Claude)",
            Self::Gemini => "Google Gemini",
            _ => self.as_str(),
        }
    }

    /// The numbers of the first version: OpenAI and DeepSeek 0, Gemini 1, Claude 2.
    #[must_use]
    pub const fn from_kind_i32(kind: i32) -> Self {
        match kind {
            1 => Self::Gemini,
            2 => Self::Claude,
            _ => Self::OpenAi,
        }
    }

    /// Programs on the user's own PC or network: their address can change and a key is optional.
    #[must_use]
    pub const fn own_address(self) -> bool {
        matches!(self, Self::Ollama | Self::LmStudio | Self::Custom)
    }

    /// The address of the service; none for `Custom`.
    #[must_use]
    pub const fn base(self) -> &'static str {
        match self {
            Self::OpenRouter => "https://openrouter.ai/api/v1",
            Self::OpenAi => "https://api.openai.com/v1",
            Self::Claude => "https://api.anthropic.com/v1",
            Self::DeepSeek => "https://api.deepseek.com",
            Self::Gemini => "https://generativelanguage.googleapis.com/v1beta",
            Self::Mistral => "https://api.mistral.ai/v1",
            Self::Groq => "https://api.groq.com/openai/v1",
            Self::Xai => "https://api.grok.com/v1",
            Self::Together => "https://api.together.ai/v1",
            Self::Fireworks => "https://api.fireworks.ai/inference/v1",
            Self::Perplexity => "https://api.perplexity.ai/orchestrator/v1",
            Self::Cohere => "https://api.cohere.ai/compatibility/v1",
            Self::Ollama => "http://127.0.0.1:11434/v1",
            Self::LmStudio => "http://127.0.0.1:1234/v1",
            Self::Custom => "",
        }
    }

    /// Its documentation says it understands `stream_options`. The others are not asked for
    /// token counts, since some refuse what they do not know.
    #[must_use]
    pub const fn counts_tokens(self) -> bool {
        matches!(
            self,
            Self::OpenRouter
                | Self::OpenAi
                | Self::DeepSeek
                | Self::Groq
                | Self::Xai
                | Self::Fireworks
                | Self::Perplexity
                | Self::Ollama
        )
    }
}
