use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct EdgeAccessPage {
    pub maintenance: MaintenanceState,
    pub protection: ProtectionState,
    #[serde(default, rename = "ipAllowlist")]
    pub ip_allowlist: Option<IpAllowlistState>,
    #[serde(default, rename = "rateLimit")]
    pub rate_limit: Option<RateLimitState>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MaintenanceState {
    pub enabled: bool,
    #[serde(default)]
    pub since: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProtectionState {
    pub enabled: bool,
    #[serde(default)]
    pub username: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct IpAllowlistState {
    pub enabled: bool,
    #[serde(default)]
    pub entries: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RateLimitState {
    pub enabled: bool,
    #[serde(default)]
    pub per_minute: Option<u32>,
}
