use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseUpdates {
    pub engine: String,
    pub current: CurrentVersion,
    #[serde(default)]
    pub available: Vec<Offer>,
    #[serde(default)]
    pub checked_at: Option<String>,
    #[serde(default)]
    pub running: Option<Upgrade>,
    #[serde(default)]
    pub last: Option<Upgrade>,
    pub pooler: PoolerState,
    #[serde(default)]
    pub blocked_reason: Option<String>,
}

impl DatabaseUpdates {
    pub fn offered(&self, kind: UpdateKind) -> Option<&Offer> {
        self.available.iter().find(|offer| offer.kind == kind)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolerState {
    pub enabled: bool,
    #[serde(default)]
    pub migration: Option<Upgrade>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurrentVersion {
    pub major: u32,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpdateKind {
    Minor,
    Major,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub kind: UpdateKind,
    pub to_major: u32,
    pub to_version: String,
    pub estimate: Estimate,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    pub total_seconds: u64,
    pub downtime_seconds: u64,
    #[serde(default)]
    pub data_bytes: u64,
    pub basis: EstimateBasis,
    #[serde(default)]
    pub consumers: Vec<Consumer>,
    #[serde(default)]
    pub required_free_bytes: u64,
    #[serde(default)]
    pub free_bytes: Option<u64>,
    #[serde(default)]
    pub fits: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EstimateBasis {
    Default,
    Measured,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Consumer {
    pub service_environment_id: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum UpgradeTarget {
    Minor,
    Major {
        #[serde(rename = "toMajor")]
        to_major: u32,
    },
}

impl UpgradeTarget {
    pub fn of(offer: &Offer) -> Self {
        match offer.kind {
            UpdateKind::Minor => UpgradeTarget::Minor,
            UpdateKind::Major => UpgradeTarget::Major {
                to_major: offer.to_major,
            },
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Upgrade {
    pub id: String,
    #[serde(default)]
    pub service_environment_id: String,
    pub kind: UpgradeKind,
    #[serde(default)]
    pub from_version: Option<String>,
    #[serde(default)]
    pub to_version: Option<String>,
    pub status: UpgradeStatus,
    #[serde(default)]
    pub phase: Option<String>,
    #[serde(default)]
    pub phases: Vec<UpgradePhase>,
    pub estimate: UpgradeEstimate,
    pub started_at: String,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub rollback_available_until: Option<String>,
    #[serde(default)]
    pub started_by: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UpgradeKind {
    Minor,
    Major,
    Pooler,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpgradeStatus {
    Running,
    Succeeded,
    Failed,
    RollingBack,
    RolledBack,
    #[serde(other)]
    Unknown,
}

impl UpgradeStatus {
    pub fn in_flight(self) -> bool {
        matches!(self, UpgradeStatus::Running | UpgradeStatus::RollingBack)
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpgradePhase {
    pub key: String,
    pub label: String,
    pub status: PhaseStatus,
    #[serde(default)]
    pub estimated_seconds: u64,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PhaseStatus {
    Pending,
    Running,
    Done,
    Failed,
    Skipped,
    Undone,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpgradeEstimate {
    pub total_seconds: u64,
    pub downtime_seconds: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_ask_for_a_minor_update_with_its_kind_alone() {
        assert_eq!(
            serde_json::to_value(UpgradeTarget::Minor).unwrap(),
            serde_json::json!({ "kind": "minor" })
        );
    }

    #[test]
    fn it_should_ask_for_a_major_update_with_the_major_it_goes_to() {
        assert_eq!(
            serde_json::to_value(UpgradeTarget::Major { to_major: 18 }).unwrap(),
            serde_json::json!({ "kind": "major", "toMajor": 18 })
        );
    }

    #[test]
    fn it_should_read_a_move_to_the_pooler_as_its_own_kind() {
        let kind: UpgradeKind = serde_json::from_str("\"pooler\"").unwrap();
        assert_eq!(kind, UpgradeKind::Pooler);
    }

    #[test]
    fn it_should_read_a_rollback_in_progress_as_still_in_flight() {
        let status: UpgradeStatus = serde_json::from_str("\"rollingBack\"").unwrap();
        assert!(status.in_flight());
    }

    #[test]
    fn it_should_read_a_status_it_does_not_know_as_settled() {
        let status: UpgradeStatus = serde_json::from_str("\"paused\"").unwrap();
        assert!(!status.in_flight());
    }
}
