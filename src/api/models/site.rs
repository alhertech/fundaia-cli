use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{AnalyticsEntry, AnalyticsPoint};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteAnalytics {
    #[serde(default)]
    pub range: String,
    #[serde(default)]
    pub measuring: SiteMeasuring,
    #[serde(default)]
    pub country_source: Option<SiteCountrySource>,
    #[serde(default)]
    pub totals: SiteTotals,
    #[serde(default)]
    pub series: Vec<AnalyticsPoint>,
    #[serde(default)]
    pub breakdowns: BTreeMap<String, Vec<AnalyticsEntry>>,
    #[serde(default)]
    pub funnel: SiteFunnel,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteMeasuring {
    #[serde(default)]
    pub visits: bool,
    #[serde(default)]
    pub behaviour: bool,
    #[serde(default)]
    pub countries: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SiteCountrySource {
    pub text: String,
    pub href: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SiteTotals {
    #[serde(default)]
    pub pageviews: u64,
    #[serde(default)]
    pub visitors: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteFunnel {
    #[serde(default)]
    pub sign_ups: u64,
    #[serde(default)]
    pub steps: Vec<SiteFunnelStep>,
    #[serde(default)]
    pub activation: SiteActivation,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteFunnelStep {
    pub step: String,
    #[serde(default)]
    pub reached: u64,
    #[serde(default)]
    pub of_previous: Option<f64>,
    #[serde(default)]
    pub of_sign_ups: Option<f64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteActivation {
    #[serde(default)]
    pub within7d: u64,
    #[serde(default)]
    pub old_enough_for7d: u64,
    #[serde(default)]
    pub share7d: Option<f64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteExclusion {
    pub user_id: String,
    pub workspaces: u64,
    pub steps_removed: u64,
    pub arrival_forgotten: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SiteExclusionAnswer {
    pub exclusion: SiteExclusion,
}
