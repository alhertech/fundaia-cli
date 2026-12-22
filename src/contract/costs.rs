use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostWindow {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub kind: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BudgetStatus {
    pub budget_micros: i64,
    pub action: String,
    pub spent_micros: i64,
    pub projected_micros: i64,
    pub percent: i64,
    pub projected_percent: i64,
    pub reached: Option<i64>,
    pub over_budget: bool,
    pub projected_over: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CostForecast {
    pub spent_micros: i64,
    pub projected_micros: i64,
    pub remaining_micros: i64,
    pub daily_rate_micros: i64,
    pub observed_hours: i64,
    pub hours_left: i64,
    pub confidence: String,
    pub note: Option<String>,
    pub included_micros: i64,
    pub beyond_plan_micros: i64,
    pub projected_bill_micros: i64,
    pub exhausts_included_at: Option<String>,
}
