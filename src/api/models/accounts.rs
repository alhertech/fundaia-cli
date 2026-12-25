use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartedAuthorization {
    pub user_code: String,
    pub device_secret: String,
    pub verification_uri: String,
    pub verification_uri_complete: String,
    pub interval_seconds: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectedAuthorization {
    pub status: String,
    #[serde(default)]
    pub token: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ServerVersion {
    pub platform: String,
    #[serde(default)]
    pub revision: Option<String>,
    #[serde(default)]
    pub modules: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
pub struct Principal {
    pub principal: Option<PrincipalIdentity>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrincipalIdentity {
    pub id: String,
    pub display_name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubAppInstallation {
    pub account: String,
    pub yours: bool,
    pub install_url: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubAppStatus {
    pub configured: bool,
    #[serde(default)]
    pub login: Option<String>,
    pub installed: bool,
    #[serde(default)]
    pub install_url: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignIn {
    pub id: String,
    pub at: String,
    pub method: String,
    pub outcome: String,
    pub client_address: String,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub detail: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SignInPage {
    #[serde(rename = "signIns")]
    pub sign_ins: Vec<SignIn>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthSession {
    pub id: String,
    pub created_at: String,
    pub last_seen_at: String,
    #[serde(default)]
    pub client_address: Option<String>,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub current: bool,
    #[serde(default)]
    pub pending: bool,
}

#[derive(Debug, Deserialize)]
pub struct AuthSessionPage {
    pub sessions: Vec<AuthSession>,
}
