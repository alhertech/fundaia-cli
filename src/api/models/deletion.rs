use serde::Deserialize;

use super::DnsCleanup;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Deletion {
    pub dns: DnsCleanup,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DeletionPreview {
    pub project_id: String,
    pub name: String,
    pub slug: String,
    pub environments: Vec<DeletionEnvironment>,
    pub outside_references: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DeletionEnvironment {
    pub name: String,
    pub services: Vec<DeletionService>,
    pub loose_volumes: Vec<DeletionVolume>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DeletionService {
    pub name: String,
    pub volumes: Vec<DeletionVolume>,
    pub domains: Vec<String>,
    pub backups: u64,
    pub backup_bytes: u64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DeletionVolume {
    pub name: String,
    pub used_bytes: u64,
    pub measured: bool,
}
