use serde::{Deserialize, Serialize};

use super::Domain;

#[derive(Debug, Deserialize)]
pub struct DnsProviders {
    #[serde(default)]
    pub cloudflare: Option<CloudflareProvider>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudflareProvider {
    pub oauth: bool,
    #[serde(default)]
    pub token_template_url: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DnsDetection {
    pub host: String,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub connection: Option<ReachingConnection>,
    #[serde(default)]
    pub existing: Vec<ExistingRecord>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReachingConnection {
    pub id: String,
    pub account_name: String,
}

#[derive(Debug, Deserialize)]
pub struct ExistingRecord {
    #[serde(rename = "type")]
    pub kind: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct DnsConnectionsPage {
    pub connections: Vec<DnsConnection>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsConnection {
    pub id: String,
    pub provider: String,
    pub method: String,
    pub account_name: String,
    #[serde(default)]
    pub zones: Vec<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub last_used_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DnsAutomation {
    pub zone: String,
    #[serde(default)]
    pub created: Vec<AutomatedRecord>,
    #[serde(default)]
    pub skipped: Vec<SkippedRecord>,
    #[serde(default)]
    pub conflicts: Vec<ConflictingRecord>,
}

#[derive(Debug, Deserialize)]
pub struct AutomatedRecord {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct SkippedRecord {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ConflictingRecord {
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct AutomatedDomain {
    #[serde(flatten)]
    pub automation: DnsAutomation,
    pub domain: Domain,
}

#[derive(Debug, Deserialize)]
pub struct AddedDomain {
    pub domain: Domain,
    #[serde(default)]
    pub automation: Option<DnsAutomation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainAutomation {
    pub provider: String,
    pub zone: String,
    #[serde(default)]
    pub records: u32,
    #[serde(default)]
    pub connection_id: Option<String>,
}
