use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentGlimpse {
    pub name: String,
    pub slug: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Freeze {
    pub id: String,
    #[serde(default)]
    pub environment: Option<EnvironmentGlimpse>,
    pub reason: String,
    #[serde(default)]
    pub window_description: Option<String>,
    #[serde(default)]
    pub ends_at: Option<String>,
    #[serde(default)]
    pub active: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FreezeState {
    pub reason: String,
    #[serde(default)]
    pub until: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingFreeze {
    pub reason: String,
    pub starts_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldDeployment {
    pub service: String,
    pub trigger: String,
    #[serde(default)]
    pub commit_sha: Option<String>,
    #[serde(default)]
    pub git_tag: Option<String>,
    #[serde(default)]
    pub hook: Option<String>,
    pub held_at: String,
}

#[derive(Debug, Deserialize)]
pub struct FreezeStatus {
    pub environment: EnvironmentGlimpse,
    #[serde(default)]
    pub protected: bool,
    #[serde(default)]
    pub frozen: Option<FreezeState>,
    #[serde(default)]
    pub upcoming: Option<UpcomingFreeze>,
    #[serde(default)]
    pub held: Vec<HeldDeployment>,
    #[serde(default)]
    pub everywhere: Vec<Freeze>,
}

#[derive(Debug, Deserialize)]
pub struct FreezeAnswer {
    pub freeze: Freeze,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledActionRun {
    pub fired_at: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduledAction {
    pub id: String,
    pub description: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub next_run_at: Option<String>,
    #[serde(default)]
    pub last_run: Option<ScheduledActionRun>,
}

#[derive(Debug, Deserialize)]
pub struct ScheduledActionsPage {
    pub actions: Vec<ScheduledAction>,
}

#[derive(Debug, Deserialize)]
pub struct ScheduledActionAnswer {
    pub action: ScheduledAction,
}

#[derive(Debug, Deserialize)]
pub struct NamedService {
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoPromotion {
    pub id: String,
    pub from: EnvironmentGlimpse,
    pub to: EnvironmentGlimpse,
    #[serde(default)]
    pub services: Vec<NamedService>,
    pub healthy_minutes: u32,
    #[serde(default)]
    pub last_status: Option<String>,
    #[serde(default)]
    pub last_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AutoPromotionsPage {
    pub rules: Vec<AutoPromotion>,
}

#[derive(Debug, Deserialize)]
pub struct AutoPromotionAnswer {
    pub rule: AutoPromotion,
}

#[derive(Debug, Deserialize)]
pub struct ProtectionAnswer {
    pub environment: EnvironmentGlimpse,
    pub protected: bool,
    #[serde(default)]
    pub changed: bool,
}
