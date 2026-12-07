use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub monthly_cents: u64,
    #[serde(default)]
    pub included_cents: u64,
    #[serde(default)]
    pub memory_mb_per_service: Option<u64>,
    #[serde(default)]
    pub cpus_per_service: Option<f64>,
    #[serde(default)]
    pub replicas_per_service: Option<u64>,
    #[serde(default)]
    pub volume_mb_ceiling: Option<u64>,
    #[serde(default)]
    pub self_serve: bool,
    #[serde(default)]
    pub custom_plan_id: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UnitPrices {
    pub version: u32,
    pub memory_micros_per_gib_month: i64,
    pub cpu_micros_per_vcpu_month: i64,
    pub volume_micros_per_gib_month: i64,
    pub egress_micros_per_gib: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCatalogue {
    #[serde(default)]
    pub plans: Vec<Plan>,
    #[serde(default)]
    pub selling: bool,
    #[serde(default = "seats_are_open")]
    pub seats_available: bool,
    #[serde(default)]
    pub prices: Option<UnitPrices>,
}

fn seats_are_open() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BillingStanding {
    #[default]
    Unbilled,
    Active,
    Warning,
    Suspended,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServiceUsage {
    pub service_environment_id: String,
    pub service_name: Option<String>,
    pub cost_micros: i64,
    pub memory_mib_seconds: f64,
    pub cpu_millis: f64,
    pub volume_mib_seconds: f64,
    pub egress_bytes: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StorageUsage {
    pub committed_mb: u64,
    pub used_bytes: u64,
    pub ceiling_mb: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WorkspaceBilling {
    pub workspace_id: String,
    pub standing: BillingStanding,
    pub subscribed: bool,
    pub governed: bool,
    pub plan: Option<Plan>,
    pub period_start: Option<String>,
    pub period_end: Option<String>,
    pub accrued_cents: u64,
    pub included_cents: u64,
    pub monthly_cents: u64,
    pub overage_cents: u64,
    pub hard_limit_cents: Option<u64>,
    pub warning_percent: Option<u64>,
    pub offered_custom_plan: Option<Plan>,
    pub services: Vec<ServiceUsage>,
    pub storage: Option<StorageUsage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CustomPlanStatus {
    Offered,
    Subscribed,
    Archived,
    Expired,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomPlan {
    pub id: String,
    pub workspace_id: String,
    #[serde(default)]
    pub workspace_name: Option<String>,
    pub name: String,
    pub monthly_cents: u64,
    pub included_cents: u64,
    #[serde(default)]
    pub memory_mb_per_service: Option<u64>,
    #[serde(default)]
    pub cpus_per_service: Option<f64>,
    #[serde(default)]
    pub replicas_per_service: Option<u64>,
    #[serde(default)]
    pub volume_mb_ceiling: Option<u64>,
    pub status: CustomPlanStatus,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub offer_expires_at: Option<String>,
    #[serde(default)]
    pub payment_url: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct CustomPlansPage {
    #[serde(default)]
    pub plans: Vec<CustomPlan>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomPlanFields {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monthly_cents: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub included_cents: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mb_per_service: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpus_per_service: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replicas_per_service: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume_mb_ceiling: Option<u64>,
}
