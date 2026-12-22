use serde::{Deserialize, Serialize, Serializer};

const LARGEST_WHOLE: f64 = 9_007_199_254_740_991.0;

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
    #[serde(default, serialize_with = "whole_without_decimals")]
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

fn whole_without_decimals<S: Serializer>(
    value: &Option<f64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        None => serializer.serialize_none(),
        Some(whole) if whole.fract() == 0.0 && whole.abs() <= LARGEST_WHOLE => {
            serializer.serialize_i64(*whole as i64)
        }
        Some(value) => serializer.serialize_f64(*value),
    }
}
