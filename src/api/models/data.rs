use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataOverview {
    pub status: DataStatus,
    pub relations: Vec<DataRelation>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub relations_dropped: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataStatus {
    pub reachable: bool,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub database: Option<String>,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub missing_variables: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataRelation {
    pub name: String,
    pub kind: String,
    pub column_count: u64,
    #[serde(default)]
    pub estimated_rows: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryOutcome {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub has_more: bool,
    pub limit: u64,
    pub cells_truncated: bool,
    pub rows_dropped: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub columns_dropped: bool,
    #[serde(default)]
    pub failure: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionOutcome {
    pub committed: bool,
    #[serde(default)]
    pub rehearsal: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub affected_rows: Option<u64>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub cells_truncated: bool,
    pub rows_dropped: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub columns_dropped: bool,
    #[serde(default)]
    pub failure: Option<String>,
}
