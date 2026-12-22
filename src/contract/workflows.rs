use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkflowJobSummary {
    pub key: String,
    pub name: String,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WorkflowLogLine {
    pub sequence: u64,
    pub at: String,
    #[serde(default)]
    pub step: Option<u64>,
    pub message: String,
}
