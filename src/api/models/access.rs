use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct RepositoryAccessPage {
    #[serde(default)]
    pub request: Option<RepositoryAccessRequest>,
    #[serde(default)]
    pub history: Vec<RepositoryAccessRequest>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryAccessRequest {
    pub id: String,
    #[serde(rename = "repoFullName")]
    pub repo_full_name: String,
    #[serde(rename = "ownerLogin")]
    pub owner_login: String,
    #[serde(default, rename = "ownerName")]
    pub owner_name: Option<String>,
    #[serde(default, rename = "installedOnAccount")]
    pub installed_on_account: bool,
    #[serde(default)]
    pub email: Option<String>,
    pub state: String,
    #[serde(rename = "detectedAt")]
    pub detected_at: String,
    #[serde(default, rename = "sentAt")]
    pub sent_at: Option<String>,
    #[serde(default, rename = "openedAt")]
    pub opened_at: Option<String>,
    #[serde(default, rename = "grantedAt")]
    pub granted_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SentRepositoryAccess {
    pub request: RepositoryAccessRequest,
    #[serde(rename = "approveUrl")]
    pub approve_url: String,
}

#[derive(Debug, Deserialize)]
pub struct ApprovalsPage {
    pub approvals: Vec<Approval>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    #[serde(rename = "serviceEnvironmentId")]
    pub service_environment_id: String,
    #[serde(rename = "commitSha")]
    pub commit_sha: String,
    #[serde(default, rename = "commitSubject")]
    pub commit_subject: Option<String>,
    #[serde(default, rename = "authorLogin")]
    pub author_login: Option<String>,
    pub reason: String,
    pub state: String,
    #[serde(rename = "requestedAt")]
    pub requested_at: String,
    #[serde(default, rename = "deploymentId")]
    pub deployment_id: Option<String>,
}
