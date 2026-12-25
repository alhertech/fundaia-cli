use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct ReplicaServer {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ReplicaContainer {
    pub ordinal: u32,
    pub container: String,
    pub server: ReplicaServer,
    pub host: String,
    pub port: u32,
    pub state: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplicaSet {
    pub requested: u32,
    #[serde(default)]
    pub spread: bool,
    #[serde(default)]
    pub running: u32,
    #[serde(default)]
    pub replicas: Vec<ReplicaContainer>,
    #[serde(default)]
    pub autoscale: Option<Autoscale>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Autoscale {
    #[serde(default)]
    pub policy: Option<AutoscalePolicy>,
    #[serde(default)]
    pub desired: u32,
    #[serde(default)]
    pub current: Option<u32>,
    #[serde(default)]
    pub waiting_for_approval: bool,
    #[serde(default)]
    pub decisions: Vec<AutoscaleDecision>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoscalePolicy {
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoscaleDecision {
    pub at: String,
    pub from: u32,
    pub to: u32,
    pub outcome: String,
    #[serde(default)]
    pub reason: String,
}
