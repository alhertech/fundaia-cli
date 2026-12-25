use fundaia_contract::variables::{ServiceDifference, VariableDifference};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct EnvironmentsPage {
    pub environments: Vec<Environment>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub id: String,
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub service_count: Option<u32>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub protected: bool,
}

#[derive(Debug, Deserialize)]
pub struct EnvironmentPage {
    pub environment: Environment,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromotedImage {
    pub number: u32,
    #[serde(default)]
    pub commit_sha: Option<String>,
    #[serde(default)]
    pub git_tag: Option<String>,
    #[serde(default)]
    pub image_reference: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromotionStep {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub source: Option<PromotedImage>,
    #[serde(default)]
    pub current: Option<PromotedImage>,
}

#[derive(Debug, Deserialize)]
pub struct PromotionPlan {
    pub from: Environment,
    pub to: Environment,
    #[serde(default)]
    pub services: Vec<PromotionStep>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopiedVolume {
    pub mount_path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataCopyStep {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub volumes: Vec<CopiedVolume>,
    #[serde(default)]
    pub safety_backups: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct DataCopyPlan {
    pub from: Environment,
    pub to: Environment,
    #[serde(default)]
    pub services: Vec<DataCopyStep>,
}

#[derive(Debug, Deserialize)]
pub struct EnvironmentComparison {
    pub from: Environment,
    pub to: Environment,
    #[serde(default)]
    pub shared: VariableDifference,
    #[serde(default)]
    pub services: Vec<ServiceDifference>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedEnvironment {
    pub environment: Environment,
    #[serde(default)]
    pub copied_from: Option<Environment>,
    #[serde(default)]
    pub services: Vec<ServiceCopy>,
}

#[derive(Debug, Deserialize)]
pub struct CopiedServicePage {
    pub service: ServiceCopy,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCopy {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct PreviewStatus {
    pub enabled: bool,
    #[serde(default)]
    pub previews: Vec<Preview>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub environment: PreviewEnvironment,
    pub number: u64,
    pub branch: String,
    #[serde(default)]
    pub title: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct PreviewEnvironment {
    pub slug: String,
}
