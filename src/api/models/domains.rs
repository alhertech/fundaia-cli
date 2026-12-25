use serde::{Deserialize, Serialize};

use super::enabled_by_default;

use super::dns::DomainAutomation;
#[derive(Debug, Deserialize)]
pub struct DomainsPage {
    pub domains: Vec<Domain>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DnsCleanup {
    pub removed: Vec<DnsRecordLine>,
    pub left: Vec<DnsRecordLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsRecordLine {
    pub host: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Domain {
    pub id: String,
    pub host: String,
    pub kind: String,
    pub state: String,
    #[serde(default)]
    pub dns_instructions: Option<String>,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    pub url: String,
    #[serde(default)]
    pub cname_target: Option<String>,
    #[serde(default)]
    pub dns_label: Option<String>,
    #[serde(default)]
    pub verification_error: Option<String>,
    #[serde(default)]
    pub ownership: Option<DomainOwnership>,
    #[serde(default)]
    pub steps: Option<Vec<DomainStep>>,
    #[serde(default)]
    pub automation: Option<DomainAutomation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainOwnership {
    pub name: String,
    pub value: String,
    pub verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainStep {
    pub name: String,
    pub state: String,
    pub detail: String,
}
