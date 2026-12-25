use serde::Deserialize;

use super::Environment;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub project: ImportedProject,
    #[serde(default)]
    pub services: Vec<ImportedService>,
    #[serde(default)]
    pub missing_secrets: Vec<MissingSecret>,
}

#[derive(Debug, Deserialize)]
pub struct ImportedProject {
    pub name: String,
    pub slug: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedService {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct MissingSecret {
    #[serde(default)]
    pub service: Option<String>,
    pub key: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeImport {
    pub project: ImportedProject,
    pub environment: Environment,
    #[serde(default)]
    pub created_project: bool,
    #[serde(default)]
    pub services: Vec<ComposeImportedService>,
    #[serde(default)]
    pub pending_variables: Vec<PendingVariable>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComposeImportedService {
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
pub struct PendingVariable {
    pub service: String,
    pub key: String,
}

#[derive(Debug, Deserialize)]
pub struct StacksPage {
    pub stacks: Vec<StackSummary>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackSummary {
    pub key: String,
    pub display_name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub memory_mb: u32,
    #[serde(default)]
    pub services: Vec<StackMember>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StackMember {
    pub name: String,
    #[serde(default)]
    pub public: bool,
}

#[derive(Debug, Deserialize)]
pub struct PlacedStack {
    pub project: ImportedProject,
    pub environment: Environment,
    pub stack: PlacedStackName,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub services: Vec<PlacedStackService>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedStackName {
    pub display_name: String,
    #[serde(default)]
    pub sign_in: String,
}

#[derive(Debug, Deserialize)]
pub struct PlacedStackService {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub notes: Vec<String>,
}
