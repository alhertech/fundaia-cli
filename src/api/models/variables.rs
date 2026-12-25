use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct VariablesPage {
    pub variables: Vec<Variable>,
    #[serde(default)]
    pub notice: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Variable {
    pub id: String,
    pub key: String,
    pub kind: String,
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub write_only: bool,
    #[serde(default)]
    pub sealed_at: Option<String>,
}

impl Variable {
    pub fn is_sealed(&self) -> bool {
        self.sealed_at.is_some()
    }
}

#[derive(Debug, Serialize)]
pub struct VariableDraft {
    pub key: String,
    pub value: String,
    pub secret: bool,
}

#[derive(Debug, Deserialize)]
pub struct SharedVariablesPage {
    pub project: Vec<Variable>,
    pub environment: SharedEnvironment,
    #[serde(default)]
    pub notice: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SharedEnvironment {
    pub name: String,
    #[serde(default)]
    pub variables: Vec<Variable>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ResolvedVariables {
    #[serde(default)]
    pub variables: Vec<ResolvedVariable>,
    #[serde(default)]
    pub withheld: Vec<WithheldVariable>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ResolvedVariable {
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub secret: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct WithheldVariable {
    pub key: String,
    #[serde(default)]
    pub reason: String,
}
