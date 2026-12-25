use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct RequestWindow {
    pub requests: Vec<InspectedRequest>,
    pub summary: RequestSummary,
    #[serde(default)]
    pub capacity: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestSummary {
    pub total: u32,
    #[serde(default)]
    pub p50_millis: Option<u64>,
    #[serde(default)]
    pub p95_millis: Option<u64>,
    #[serde(default)]
    pub server_error_percent: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InspectedRequest {
    pub sequence: u64,
    pub at: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub duration_millis: u64,
    #[serde(default)]
    pub client_address: Option<String>,
    #[serde(default)]
    pub user_agent: Option<String>,
    #[serde(default)]
    pub cached: bool,
    #[serde(default)]
    pub woke: bool,
    #[serde(default)]
    pub web_socket: bool,
    #[serde(default)]
    pub blocked_by: Option<String>,
}
