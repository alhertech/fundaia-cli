use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageAnswer {
    pub status_page: StatusPageSettings,
    #[serde(default)]
    pub view: Option<StatusPageView>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageSettings {
    pub enabled: bool,
    #[serde(default)]
    pub shown_title: String,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageView {
    pub status: String,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub uptime_percent: Option<f64>,
    #[serde(default)]
    pub window_days: Option<u32>,
    #[serde(default)]
    pub services: Vec<StatusPageServiceView>,
    #[serde(default)]
    pub incidents: Vec<StatusIncident>,
    #[serde(default)]
    pub maintenance: Vec<StatusMaintenance>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageServiceView {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub uptime_percent: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusIncidentUpdate {
    pub state: String,
    #[serde(default)]
    pub message: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusIncident {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub impact: String,
    pub state: String,
    #[serde(default)]
    pub affected: Vec<String>,
    pub created_at: String,
    #[serde(default)]
    pub updates: Vec<StatusIncidentUpdate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusMaintenance {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub affected: Vec<String>,
    pub starts_at: String,
    pub ends_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusTimeline {
    #[serde(default)]
    pub incidents: Vec<StatusIncident>,
    #[serde(default)]
    pub maintenance: Vec<StatusMaintenance>,
    #[serde(default)]
    pub subscribers: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct StatusTimelineAnswer {
    pub timeline: StatusTimeline,
}

#[derive(Debug, Deserialize)]
pub struct StatusIncidentAnswer {
    pub incident: StatusIncident,
}

#[derive(Debug, Deserialize)]
pub struct StatusIncidentRemoved {
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct StatusIncidentRemoval {
    pub removed: StatusIncidentRemoved,
}

#[derive(Debug, Deserialize)]
pub struct StatusMaintenanceAnswer {
    #[serde(default)]
    pub outcome: Option<String>,
    pub maintenance: StatusMaintenance,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformComponentView {
    pub name: String,
    pub status: String,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub uptime_percent: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformStatusView {
    pub status: String,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub uptime_percent: Option<f64>,
    #[serde(default)]
    pub window_days: Option<u32>,
    #[serde(default)]
    pub components: Vec<PlatformComponentView>,
    #[serde(default)]
    pub incidents: Vec<StatusIncident>,
    #[serde(default)]
    pub maintenance: Vec<StatusMaintenance>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusPageChange {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timezone: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub services: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotate_token: Option<bool>,
}
