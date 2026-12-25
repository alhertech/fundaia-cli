use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize)]
pub struct AutofixPage {
    pub runs: Vec<AutofixRun>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutofixRun {
    pub id: String,
    pub status: String,
    pub step: String,
    pub model: String,
    #[serde(default)]
    pub diagnosis: Option<String>,
    #[serde(default, rename = "pullRequestUrl")]
    pub pull_request_url: Option<String>,
    #[serde(default, rename = "costMicros")]
    pub cost_micros: i64,
    #[serde(default, rename = "failureMessage")]
    pub failure_message: Option<String>,
    #[serde(rename = "startedAt")]
    pub started_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct IncidentsPage {
    pub incidents: Vec<Incident>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Incident {
    pub id: String,
    pub shape: String,
    #[serde(default, rename = "sampleMessage")]
    pub sample_message: String,
    pub level: String,
    pub occurrences: u64,
    #[serde(rename = "firstSeenAt")]
    pub first_seen_at: String,
    #[serde(rename = "lastSeenAt")]
    pub last_seen_at: String,
    #[serde(default, rename = "lastTraceId")]
    pub last_trace_id: Option<String>,
    pub status: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutofixPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_service_environment_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimum_occurrences: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub daily_limit: Option<u32>,
}

impl AutofixPatch {
    pub fn is_empty(&self) -> bool {
        self.mode.is_none()
            && self.agent_service_environment_id.is_none()
            && self.model.is_none()
            && self.minimum_occurrences.is_none()
            && self.daily_limit.is_none()
    }
}

#[derive(Debug, Deserialize)]
pub struct AutofixRunPage {
    pub run: AutofixRun,
}
