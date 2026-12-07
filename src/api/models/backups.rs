use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupsPage {
    #[serde(default)]
    pub schedules: Vec<String>,
    #[serde(default)]
    pub next_at: Option<String>,
    #[serde(default)]
    pub supported: bool,
    #[serde(default)]
    pub remote: Option<String>,
    #[serde(default)]
    pub remote_encrypted: Option<bool>,
    #[serde(default)]
    pub remotes: Vec<BackupRemote>,
    #[serde(default)]
    pub backups: Vec<Backup>,
}

impl BackupsPage {
    pub fn replicates(&self) -> bool {
        self.remote.is_some() || !self.remotes.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRemote {
    pub kind: ReplicaKind,
    pub remote: String,
    #[serde(default)]
    pub encrypted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    pub id: String,
    #[serde(default)]
    pub service_environment_id: Option<String>,
    #[serde(default)]
    pub schedule: Option<String>,
    pub status: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub failure_message: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub replicated_at: Option<String>,
    #[serde(default)]
    pub replication_error: Option<String>,
    #[serde(default)]
    pub method: BackupMethod,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub phase: Option<String>,
    #[serde(default)]
    pub restorable: Option<Restorable>,
    #[serde(default)]
    pub estimated_stop_seconds: Option<u64>,
    #[serde(default)]
    pub encrypted: Option<bool>,
    #[serde(default)]
    pub replicas: Vec<Replica>,
}

impl Backup {
    pub fn is_running(&self) -> bool {
        self.status == "running"
    }

    pub fn stop_seconds(&self) -> Option<u64> {
        self.estimated_stop_seconds.or_else(|| {
            self.restorable
                .as_ref()
                .and_then(|restorable| restorable.estimated_seconds)
        })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackupMethod {
    #[default]
    Volume,
    PostgresDump,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Restorable {
    pub in_place: InPlaceRestore,
    #[serde(default)]
    pub new_environment: bool,
    #[serde(default)]
    pub estimated_seconds: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InPlaceRestore {
    NoDowntime,
    StopsService,
    Unavailable,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Replica {
    pub kind: ReplicaKind,
    #[serde(default)]
    pub remote: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub uploaded_at: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReplicaKind {
    Encrypted,
    Plain,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BackupTaken {
    pub backup: Backup,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSchedules {
    #[serde(default)]
    pub schedules: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RestoreMode {
    InPlace,
    NewEnvironment,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RestoreStatus {
    Running,
    Succeeded,
    Failed,
    RollingBack,
    RolledBack,
    #[serde(other)]
    Unknown,
}

impl RestoreStatus {
    pub fn in_flight(self) -> bool {
        matches!(self, RestoreStatus::Running | RestoreStatus::RollingBack)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Restore {
    pub id: String,
    pub backup_id: String,
    pub mode: RestoreMode,
    pub status: RestoreStatus,
    #[serde(default)]
    pub phase: Option<String>,
    pub started_at: String,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub new_environment_id: Option<String>,
    #[serde(default)]
    pub can_rollback: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RestoreAnswer {
    pub restore: Restore,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RestoresPage {
    #[serde(default)]
    pub restores: Vec<Restore>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreRequest<'a> {
    pub mode: RestoreMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment_name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<&'a str>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformBackups {
    #[serde(default)]
    pub remote: Option<String>,
    #[serde(default)]
    pub kinds: Vec<PlatformBackupKind>,
    #[serde(default)]
    pub heartbeat: Option<PlatformHeartbeat>,
    #[serde(default)]
    pub checked_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformBackupKind {
    pub kind: String,
    pub label: String,
    #[serde(default)]
    pub latest_at: Option<String>,
    #[serde(default)]
    pub count: u64,
    #[serde(default)]
    pub total_bytes: u64,
    #[serde(default)]
    pub items: Vec<PlatformBackupItem>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformBackupItem {
    pub name: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub modified_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformHeartbeat {
    #[serde(default)]
    pub last_success_at: Option<String>,
}
