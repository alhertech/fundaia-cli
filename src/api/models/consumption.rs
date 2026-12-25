use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenCounts {
    #[serde(default)]
    pub input_tokens: u64,
    #[serde(default)]
    pub output_tokens: u64,
    #[serde(default)]
    pub cache_read_tokens: u64,
    #[serde(default)]
    pub cache_creation_tokens: u64,
}

impl TokenCounts {
    pub fn total(&self) -> u64 {
        self.input_tokens + self.output_tokens + self.cache_read_tokens + self.cache_creation_tokens
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    #[serde(default)]
    pub prompts: u64,
    #[serde(default)]
    pub cost_micros: u64,
    #[serde(default)]
    pub duration_millis: u64,
    #[serde(default)]
    pub average_cost_micros: u64,
    #[serde(flatten)]
    pub tokens: TokenCounts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsagePrompt {
    pub id: String,
    pub at: String,
    pub model: String,
    #[serde(default)]
    pub cost_micros: u64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub turns: u32,
    #[serde(flatten)]
    pub tokens: TokenCounts,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsumptionPage {
    pub range: String,
    pub available: bool,
    pub totals: UsageTotals,
    pub lifetime: UsageTotals,
    #[serde(default)]
    pub since: Option<String>,
    #[serde(default)]
    pub recent: Vec<UsagePrompt>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeCounts {
    #[serde(default)]
    pub answered: u64,
    #[serde(default)]
    pub failed: u64,
    #[serde(default)]
    pub rejected: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRequest {
    pub id: String,
    pub at: String,
    pub model: String,
    pub outcome: String,
    #[serde(default)]
    pub detail: Option<String>,
    #[serde(default)]
    pub route: String,
    #[serde(default)]
    pub prompt_excerpt: String,
    #[serde(default)]
    pub prompt_chars: u64,
    #[serde(default)]
    pub images: u32,
    #[serde(default)]
    pub queued_ms: u64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub turns: u32,
    #[serde(default)]
    pub cost_micros: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveRequest {
    pub id: String,
    #[serde(default)]
    pub route: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub prompt_excerpt: String,
    #[serde(default)]
    pub started_at: Option<String>,
    pub waiting_since: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveView {
    #[serde(default)]
    pub running: u32,
    #[serde(default)]
    pub queued: u32,
    #[serde(default)]
    pub max_concurrent: u32,
    #[serde(default)]
    pub max_queued: u32,
    #[serde(default)]
    pub requests: Vec<LiveRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentActivityPage {
    pub range: String,
    pub available: bool,
    #[serde(default)]
    pub counts: OutcomeCounts,
    #[serde(default)]
    pub requests: u64,
    #[serde(default)]
    pub answered_percent: u32,
    #[serde(default)]
    pub entries: Vec<AgentRequest>,
    #[serde(default)]
    pub live: Option<LiveView>,
}
