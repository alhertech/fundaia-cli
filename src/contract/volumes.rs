use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub id: String,
    pub name: String,
    pub mount_path: String,
    #[serde(default)]
    pub mounted: bool,
    #[serde(default)]
    pub size_limit_mb: u64,
    #[serde(default)]
    pub used_bytes: u64,
    #[serde(default)]
    pub measured_at: Option<String>,
    #[serde(default)]
    pub occupancy_percent: Option<u32>,
    #[serde(default)]
    pub created_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct VolumesPage {
    pub volumes: Vec<Volume>,
}
