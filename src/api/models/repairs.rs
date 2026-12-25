use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vulnerability {
    pub package: String,
    #[serde(default)]
    pub installed: String,
    #[serde(default)]
    pub fixed_in: Option<String>,
    pub severity: String,
    #[serde(default)]
    pub advisory: Option<String>,
    #[serde(default)]
    pub title: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SecurityScan {
    pub id: String,
    pub status: String,
    #[serde(default)]
    pub step: String,
    #[serde(default)]
    pub fix: bool,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub findings: Vec<Vulnerability>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub pull_request_url: Option<String>,
    #[serde(default)]
    pub cost_micros: i64,
    #[serde(default)]
    pub failure_message: Option<String>,
    pub started_at: String,
}

#[derive(Debug, Deserialize)]
pub struct SecurityScanPage {
    pub scan: SecurityScan,
}

#[derive(Debug, Deserialize)]
pub struct SecurityScansPage {
    #[serde(default)]
    pub scans: Vec<SecurityScan>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedIssue {
    #[serde(default)]
    pub repository: String,
    pub number: u64,
    pub url: String,
}

#[derive(Debug, Deserialize)]
pub struct IssuePage {
    pub issue: LinkedIssue,
}
