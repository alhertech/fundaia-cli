use std::collections::BTreeMap;

use serde::Deserialize;

use super::enabled_by_default;

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsTotals {
    #[serde(default)]
    pub visitors: u64,
    #[serde(default)]
    pub pageviews: u64,
    #[serde(default)]
    pub requests: u64,
    #[serde(default)]
    pub views_per_visitor: Option<f64>,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct AnalyticsChange {
    #[serde(default)]
    pub visitors: Option<f64>,
    #[serde(default)]
    pub pageviews: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalyticsPoint {
    #[serde(default)]
    pub visitors: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalyticsEntry {
    pub value: String,
    #[serde(default)]
    pub count: u64,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct AnalyticsTop {
    #[serde(default)]
    pub paths: Vec<AnalyticsEntry>,
    #[serde(default)]
    pub sources: Vec<AnalyticsEntry>,
    #[serde(default)]
    pub campaigns: Vec<AnalyticsEntry>,
    #[serde(default)]
    pub countries: Vec<AnalyticsEntry>,
    #[serde(default)]
    pub browsers: Vec<AnalyticsEntry>,
    #[serde(default)]
    pub systems: Vec<AnalyticsEntry>,
    #[serde(default)]
    pub devices: Vec<AnalyticsEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsService {
    pub name: String,
    #[serde(default)]
    pub host: Option<String>,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AnalyticsEnvironment {
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct ServiceAnalytics {
    pub service: AnalyticsService,
    #[serde(default)]
    pub environment: Option<AnalyticsEnvironment>,
    #[serde(default)]
    pub range: String,
    #[serde(default)]
    pub totals: AnalyticsTotals,
    #[serde(default)]
    pub change: AnalyticsChange,
    #[serde(default)]
    pub today: AnalyticsTotals,
    #[serde(default)]
    pub series: Vec<AnalyticsPoint>,
    #[serde(default)]
    pub top: AnalyticsTop,
    #[serde(default)]
    pub statuses: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ServiceAnalyticsGlance {
    pub service: AnalyticsService,
    #[serde(default)]
    pub totals: AnalyticsTotals,
    #[serde(default)]
    pub change: AnalyticsChange,
    #[serde(default)]
    pub today: AnalyticsTotals,
}

#[derive(Debug, Deserialize)]
pub struct ProjectAnalytics {
    #[serde(default)]
    pub range: String,
    #[serde(default)]
    pub totals: AnalyticsTotals,
    #[serde(default)]
    pub change: AnalyticsChange,
    #[serde(default)]
    pub series: Vec<AnalyticsPoint>,
    #[serde(default)]
    pub services: Vec<ServiceAnalyticsGlance>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NamedReference {
    pub name: String,
}
