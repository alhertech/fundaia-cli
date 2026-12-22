use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct RevealedVariable {
    pub value: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ImportedVariables {
    #[serde(default)]
    pub imported: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparedSide {
    pub kind: String,
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparedKey {
    pub key: String,
    pub kind: String,
    #[serde(default)]
    pub value: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DifferentKey {
    pub key: String,
    pub from: ComparedSide,
    pub to: ComparedSide,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VariableDifference {
    #[serde(default)]
    pub only_in_from: Vec<ComparedKey>,
    #[serde(default)]
    pub only_in_to: Vec<ComparedKey>,
    #[serde(default)]
    pub different: Vec<DifferentKey>,
    #[serde(default)]
    pub same: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceDifference {
    pub service_id: String,
    pub name: String,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(flatten)]
    pub difference: VariableDifference,
}
