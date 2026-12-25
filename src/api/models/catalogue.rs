use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct TemplatesPage {
    pub templates: Vec<Template>,
    #[serde(default)]
    pub categories: Vec<TemplateCategory>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TemplateCategory {
    pub id: String,
    pub label: String,
    pub summary: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Template {
    pub key: String,
    pub display_name: String,
    pub image: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub memory_mb: u32,
    #[serde(default)]
    pub setup: Option<ClaudeCodeSetupOffer>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ClaudeOption {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeCodeSetupOffer {
    #[serde(default)]
    pub models: Vec<ClaudeOption>,
    #[serde(default)]
    pub efforts: Vec<ClaudeOption>,
    #[serde(default)]
    pub default_model: String,
    #[serde(default)]
    pub default_effort: String,
    #[serde(default)]
    pub token_optional: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSetup {
    pub model: String,
    pub effort: String,
    pub credential: AgentCredential,
    #[serde(default)]
    pub token_optional: bool,
    #[serde(default)]
    pub models: Vec<ClaudeOption>,
    #[serde(default)]
    pub efforts: Vec<ClaudeOption>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AgentCredential {
    pub configured: bool,
    #[serde(default)]
    pub sealed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSetupPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setup_token: Option<String>,
}

impl AgentSetupPatch {
    pub fn is_empty(&self) -> bool {
        self.model.is_none() && self.effort.is_none() && self.setup_token.is_none()
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeCodeSetupRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub setup_token: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CatalogueEntryPage {
    pub template: CatalogueEntry,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogueEntry {
    pub key: String,
    pub display_name: String,
    #[serde(default)]
    pub category_label: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub sign_in: String,
    #[serde(default)]
    pub memory_mb: u32,
    #[serde(default)]
    pub estimate: Option<CatalogueEstimate>,
    #[serde(default)]
    pub deploy_path: String,
    #[serde(default)]
    pub services: Vec<CatalogueService>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogueEstimate {
    #[serde(default)]
    pub memory_micros: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogueService {
    pub name: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub public: bool,
    #[serde(default)]
    pub memory_mb: u32,
    #[serde(default)]
    pub container_port: Option<u32>,
    #[serde(default)]
    pub volumes: Vec<String>,
    #[serde(default)]
    pub variables: Vec<CatalogueVariable>,
    #[serde(default)]
    pub offers: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct CatalogueVariable {
    pub key: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub providers: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeployLinkPlan {
    pub markdown: String,
    pub html: String,
}
