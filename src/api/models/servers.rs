use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Capacity {
    pub total_memory_mb: u64,
    #[serde(default)]
    pub used_memory_mb: Option<u64>,
    pub reserved_memory_mb: u64,
    pub committed_memory_mb: u64,
    pub available_memory_mb: u64,
    pub ports_in_use: u32,
    pub ports_total: u32,
    pub remaining_at_default_size: u32,
    pub running_low: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerCapacity {
    pub hostname: String,
    pub podman_version: String,
    pub cpus: u64,
    pub memory_total_mb: u64,
    pub memory_used_percent: u64,
    pub containers_running: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub id: String,
    pub name: String,
    pub primary: bool,
    pub address: String,
    #[serde(default)]
    pub labels: Vec<String>,
    pub status: String,
    pub schedulable: bool,
    pub draining: bool,
    #[serde(default)]
    pub capacity: Option<ServerCapacity>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub environments: Option<u64>,
    #[serde(default)]
    pub containers: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct ServerRef {
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentMove {
    pub id: String,
    pub from: ServerRef,
    pub to: ServerRef,
    pub status: String,
    pub step: String,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ServersPage {
    pub servers: Vec<Server>,
    #[serde(default)]
    pub moves: Vec<EnvironmentMove>,
}

#[derive(Debug, Deserialize)]
pub struct ServerPage {
    pub server: Server,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedEnvironment {
    pub environment: String,
    pub project: String,
    pub services: u64,
}

#[derive(Debug, Deserialize)]
pub struct ServerDetail {
    pub server: Server,
    #[serde(default)]
    pub environments: Vec<PlacedEnvironment>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrainedEnvironment {
    pub project_name: String,
    pub environment_name: String,
    #[serde(default)]
    pub to: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct DrainPlan {
    pub server: Server,
    #[serde(default)]
    pub moves: Vec<DrainedEnvironment>,
    #[serde(default)]
    pub staying: Vec<DrainedEnvironment>,
}

#[derive(Debug, Deserialize)]
pub struct MovePage {
    #[serde(rename = "move")]
    pub movement: EnvironmentMove,
}

#[derive(Debug, Deserialize)]
pub struct PlacementServer {
    pub name: String,
    pub primary: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentPlacement {
    pub server: PlacementServer,
    #[serde(rename = "move", default)]
    pub movement: Option<EnvironmentMove>,
    #[serde(default)]
    pub stays_on_primary: Vec<String>,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub missing: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct ServerPressure {
    pub name: String,
    pub before: u64,
    pub after: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RebalanceMove {
    pub project: String,
    pub environment: String,
    pub from: ServerRef,
    pub to: ServerRef,
    pub memory_mb: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RebalancePlan {
    pub summary: String,
    #[serde(default)]
    pub servers: Vec<ServerPressure>,
    #[serde(default)]
    pub moves: Vec<RebalanceMove>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMetricPoint {
    pub memory_used_mb: u64,
    pub memory_total_mb: u64,
    #[serde(default)]
    pub memory_used_percent: Option<u64>,
    #[serde(default)]
    pub disk_used_percent: Option<u64>,
    pub containers_running: u64,
    #[serde(default)]
    pub cpu_percent: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerMetrics {
    pub server: ServerRef,
    pub range: String,
    #[serde(default)]
    pub points: Vec<ServerMetricPoint>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerBootstrap {
    pub user: String,
    pub public_key: String,
    pub command: String,
    pub script: String,
}

#[derive(Debug, Deserialize)]
pub struct ConnectionTest {
    pub ok: bool,
    pub connection: String,
    #[serde(default)]
    pub identity: Option<String>,
    #[serde(default)]
    pub capacity: Option<ServerCapacity>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub hint: Option<String>,
}
