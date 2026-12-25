use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct MonitorsPage {
    pub monitors: Vec<Monitor>,
}

#[derive(Debug, Deserialize)]
pub struct MonitorPage {
    pub monitor: Monitor,
}

#[derive(Debug, Deserialize)]
pub struct CreatedMonitor {
    pub monitor: Monitor,
    #[serde(default)]
    pub ping: Option<PingAddress>,
}

#[derive(Debug, Deserialize)]
pub struct PingAddress {
    pub url: String,
    #[serde(default)]
    pub snippets: PingSnippets,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PingSnippets {
    #[serde(default)]
    pub crontab: String,
    #[serde(default)]
    pub outcome: String,
    #[serde(default)]
    pub measured: String,
    #[serde(default)]
    pub github_actions: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Heartbeat {
    #[serde(default)]
    pub schedule: Option<String>,
    #[serde(default)]
    pub token_hint: Option<String>,
    #[serde(default)]
    pub due_at: Option<String>,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub last_ping_at: Option<String>,
    #[serde(default)]
    pub last_ping_kind: Option<String>,
    #[serde(default)]
    pub last_duration_millis: Option<u64>,
    #[serde(default)]
    pub last_message: Option<String>,
    #[serde(default)]
    pub scheduled_task: Option<HeartbeatTask>,
}

#[derive(Debug, Deserialize)]
pub struct HeartbeatTask {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorPing {
    pub at: String,
    pub kind: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub duration_millis: Option<u64>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Monitor {
    pub id: String,
    pub name: String,
    pub state: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub interval_seconds: u32,
    #[serde(default)]
    pub expected_status: String,
    #[serde(default)]
    pub keyword: Option<String>,
    #[serde(default)]
    pub failures_to_alert: u32,
    #[serde(default)]
    pub last_checked_at: Option<String>,
    #[serde(default)]
    pub last_status_code: Option<u16>,
    #[serde(default)]
    pub last_response_millis: Option<u64>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub uptime: Uptime,
    #[serde(default)]
    pub sparkline: Vec<SparkPoint>,
    #[serde(default)]
    pub heartbeat: Option<Heartbeat>,
    #[serde(default)]
    pub pings: Vec<MonitorPing>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchedService {
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Uptime {
    #[serde(default)]
    pub day: Option<f64>,
    #[serde(default)]
    pub week: Option<f64>,
    #[serde(default)]
    pub month: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SparkPoint {
    #[serde(default)]
    pub average_millis: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct AlertsPage {
    pub alerts: Vec<AlertRule>,
}

#[derive(Debug, Deserialize)]
pub struct AlertPage {
    pub alert: AlertRule,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertRule {
    pub id: String,
    pub name: String,
    pub state: String,
    #[serde(default)]
    pub enabled: bool,
    pub service: WatchedService,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub fired_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Removal {
    pub removed: String,
}
