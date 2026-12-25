use fundaia_contract::edge::{IpAllowlistState, MaintenanceState, ProtectionState, RateLimitState};
use fundaia_contract::volumes::Volume;
use serde::{Deserialize, Serialize};

use super::{ClaudeCodeSetupRequest, Deployment, Domain, Environment, GithubAppInstallation};

#[derive(Debug, Serialize, Deserialize)]
pub struct ServicesPage {
    pub services: Vec<Service>,
    #[serde(default)]
    pub edges: Vec<Edge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub id: String,
    pub service_id: String,
    pub name: String,
    pub slug: String,
    pub kind: String,
    pub state: String,
    #[serde(default)]
    pub brand: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default)]
    pub repo_full_name: Option<String>,
    #[serde(default)]
    pub last_deployment_number: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasPlacement {
    pub service_id: String,
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceDetail {
    pub service: ServiceIdentity,
    pub environment: ServiceEnvironment,
    #[serde(default)]
    pub domains: Vec<Domain>,
    #[serde(default)]
    pub active_deployment: Option<Deployment>,
    #[serde(default)]
    pub live_deployment: Option<Deployment>,
    #[serde(default)]
    pub capabilities: Option<ServiceCapabilities>,
    #[serde(default)]
    pub config_format: Option<String>,
    #[serde(default)]
    pub project_environment: Option<Environment>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceIdentity {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub kind: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceEnvironment {
    pub id: String,
    pub state: String,
    #[serde(default)]
    pub maintenance: Option<MaintenanceState>,
    #[serde(default)]
    pub protection: Option<ProtectionState>,
    #[serde(default)]
    pub ip_allowlist: Option<IpAllowlistState>,
    #[serde(default)]
    pub rate_limit: Option<RateLimitState>,
    #[serde(default)]
    pub memory_mb: u32,
    #[serde(default)]
    pub cpus: f32,
    #[serde(default)]
    pub sleep_enabled: bool,
    #[serde(default)]
    pub sleep_after_minutes: u32,
    #[serde(default)]
    pub awake_schedule: Option<String>,
    #[serde(default)]
    pub awake_description: Option<String>,
    #[serde(default)]
    pub container_port: Option<u32>,
    #[serde(default)]
    pub health_path: Option<String>,
    #[serde(default)]
    pub health_path_origin: Option<String>,
    #[serde(default)]
    pub health_probe: Option<String>,
    #[serde(default)]
    pub health_probe_resolved: Option<String>,
    #[serde(default)]
    pub health_timeout_seconds: Option<u32>,
    #[serde(default)]
    pub health_interval_seconds: Option<u32>,
    #[serde(default)]
    pub health_grace_seconds: Option<u32>,
    #[serde(default)]
    pub adopted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCapabilities {
    #[serde(default)]
    pub framework: Option<String>,
    #[serde(default)]
    pub framework_version: Option<String>,
    #[serde(default)]
    pub rendering: String,
    #[serde(default)]
    pub declared_port: Option<u32>,
    #[serde(default)]
    pub endpoints: Vec<CapabilityEndpoint>,
    #[serde(default)]
    pub shallow: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityEndpoint {
    pub path: String,
    pub kind: String,
    #[serde(default)]
    pub evidence: String,
    #[serde(default)]
    pub confidence: String,
}

#[derive(Debug, Deserialize)]
pub struct ConnectionCandidates {
    pub candidates: Vec<ConnectionCandidate>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ConnectionCandidate {
    pub id: String,
    pub name: String,
    pub summary: String,
}

#[derive(Debug, Deserialize)]
pub struct ConnectionMade {
    pub connection: Connection,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub provider_name: String,
    pub keys: Vec<String>,
    pub summary: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewService {
    pub name: String,
    pub source_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo_full_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub connect_to: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploy_now: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claude: Option<ClaudeCodeSetupRequest>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment_id: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedService {
    #[serde(default)]
    pub github_app: Option<GithubAppInstallation>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptionOutcome {
    pub enabled: bool,
    pub buckets: Vec<String>,
    pub re_encrypted: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExposureOutcome {
    pub domains: Vec<Domain>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsPatch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repo_full_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replicas: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spread_replicas: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_directory: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pre_deploy_command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deploy_tag_pattern: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_probe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_timeout_seconds: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_interval_seconds: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_grace_seconds: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub health_expected_status: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restart_policy: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub restart_max_retries: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sleep_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sleep_after_minutes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_deploy: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_auto_update: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cache_ttl_seconds: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awake_schedule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awake_timezone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub awake_prewarm: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_rollback: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analytics: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autoscale: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VolumeAttached {
    pub volume: Volume,
}

#[derive(Debug, Deserialize)]
pub struct Disconnected {
    #[serde(default)]
    pub removed: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceConfigPage {
    pub config: ServiceConfig,
    #[serde(default)]
    pub stale_targets: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceConfig {
    pub format: String,
    pub container_path: String,
    pub source: String,
    pub content: String,
    #[serde(default)]
    pub warnings: Vec<String>,
    #[serde(default)]
    pub edited_at: Option<String>,
}
