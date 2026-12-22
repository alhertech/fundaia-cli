use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceProblem {
    pub kind: String,
    pub key: String,
    #[serde(default)]
    pub scope: String,
    #[serde(default)]
    pub service: Option<String>,
    #[serde(default)]
    pub service_environment_id: Option<String>,
    pub reference: String,
    #[serde(default)]
    pub suggestion: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VariableAuditPage {
    #[serde(default)]
    pub problems: Vec<ReferenceProblem>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeploymentComparison {
    pub from: u32,
    pub to: u32,
    pub same_code: bool,
    pub same_variables: bool,
    pub same_config: bool,
    #[serde(default)]
    pub changes: Vec<DeploymentChange>,
    #[serde(default)]
    pub seconds_to_live: SecondsToLive,
    pub summary: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DeploymentChange {
    pub field: String,
    #[serde(default)]
    pub before: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SecondsToLive {
    #[serde(default)]
    pub from: Option<i64>,
    #[serde(default)]
    pub to: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ComparisonPage {
    pub comparison: DeploymentComparison,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceDependencies {
    #[serde(default)]
    pub uses: Vec<DependencyLink>,
    #[serde(default)]
    pub used_by: Vec<DependencyLink>,
    #[serde(default)]
    pub redeploy_after_change: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DependencyLink {
    pub name: String,
    #[serde(default)]
    pub keys: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DependenciesPage {
    pub dependencies: ServiceDependencies,
}
