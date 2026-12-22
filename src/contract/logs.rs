use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogLine {
    pub sequence: u64,
    #[serde(default)]
    pub at: Option<String>,
    #[serde(default)]
    pub stream: String,
    #[serde(default)]
    pub level: String,
    pub message: String,
    #[serde(default)]
    pub stage: Option<String>,
    #[serde(default, rename = "traceId")]
    pub trace_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LogPage {
    pub lines: Vec<LogLine>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogMatch {
    #[serde(flatten)]
    pub line: LogLine,
    #[serde(default)]
    pub service: Option<String>,
    #[serde(default)]
    pub service_environment_id: Option<String>,
    #[serde(default)]
    pub deployment_number: Option<u32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct LogSearchPage {
    #[serde(default)]
    pub lines: Vec<LogMatch>,
}
