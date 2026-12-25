use fundaia_contract::costs::{BudgetStatus, CostForecast, CostWindow};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceCostLine {
    #[serde(default)]
    pub service_name: Option<String>,
    #[serde(default)]
    pub project_name: Option<String>,
    #[serde(default)]
    pub environment_name: Option<String>,
    #[serde(default)]
    pub live: bool,
    #[serde(default)]
    pub forecast: CostForecast,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceCosts {
    #[serde(default)]
    pub billed: bool,
    pub window: CostWindow,
    #[serde(default)]
    pub forecast: CostForecast,
    #[serde(default)]
    pub services: Vec<ServiceCostLine>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCosts {
    #[serde(default)]
    pub project_name: String,
    #[serde(default)]
    pub billed: bool,
    pub window: CostWindow,
    #[serde(default)]
    pub forecast: CostForecast,
    #[serde(default)]
    pub budget: Option<BudgetStatus>,
    #[serde(default)]
    pub services: Vec<ServiceCostLine>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectBudget {
    pub budget_micros: i64,
    #[serde(default)]
    pub action: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeldService {
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SleepPlanLine {
    pub name: String,
    #[serde(default)]
    pub sleeps: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetView {
    #[serde(default)]
    pub project_name: String,
    #[serde(default)]
    pub billed: bool,
    #[serde(default)]
    pub budget: Option<ProjectBudget>,
    #[serde(default)]
    pub status: Option<BudgetStatus>,
    #[serde(default)]
    pub held: Vec<HeldService>,
    #[serde(default)]
    pub sleep_plan: Vec<SleepPlanLine>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct BudgetChange {
    pub euros: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavingAction {
    pub kind: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub destroys: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Saving {
    pub id: String,
    #[serde(default)]
    pub project_name: Option<String>,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub explanation: String,
    #[serde(default)]
    pub monthly_saving_micros: i64,
    #[serde(default)]
    pub frees_memory_mb: i64,
    #[serde(default)]
    pub actions: Vec<SavingAction>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavingsPage {
    #[serde(default)]
    pub savings: Vec<Saving>,
    #[serde(default)]
    pub total_monthly_micros: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SavingApplication {
    pub action: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AppliedSaving {
    #[serde(default)]
    pub summary: String,
}

#[derive(Debug, Deserialize)]
pub struct DigestPreview {
    pub subject: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct DigestSent {
    #[serde(default)]
    pub to: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct AlertPreference {
    pub kind: String,
    pub enabled: bool,
}
