use serde::{Deserialize, Serialize};

use super::backups::Backup;
#[derive(Debug, Deserialize)]
pub struct WorkspacesPage {
    pub workspaces: Vec<Workspace>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default, rename = "requireSecondFactor")]
    pub require_second_factor: bool,
    #[serde(default)]
    pub closure: Option<WorkspaceClosure>,
}

#[derive(Debug, Deserialize)]
pub struct WorkspacePage {
    pub workspace: Workspace,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceClosure {
    pub phase: String,
    pub reason: String,
    pub closed_at: String,
    pub purge_at: String,
    #[serde(default)]
    pub purge_deadline: Option<String>,
    pub forget_at: String,
    #[serde(default)]
    pub purged_at: Option<String>,
    #[serde(default)]
    pub reopenable: bool,
}

#[derive(Debug, Deserialize)]
pub struct ClosurePage {
    #[serde(default)]
    pub closure: Option<WorkspaceClosure>,
}

#[derive(Debug, Deserialize)]
pub struct ExportPage {
    #[serde(default)]
    pub volumes: Vec<VolumeExport>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeExport {
    pub volume_name: String,
    #[serde(default)]
    pub backup: Option<Backup>,
}

#[derive(Debug, Deserialize)]
pub struct AccountWorkspace {
    pub name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDeletionPreview {
    #[serde(default)]
    pub refusal: Option<String>,
    #[serde(default)]
    pub closing: Vec<AccountWorkspace>,
    #[serde(default)]
    pub leaving: Vec<AccountWorkspace>,
    #[serde(default)]
    pub confirmation: String,
    #[serde(default)]
    pub reassertion_needed: bool,
}

#[derive(Debug, Deserialize)]
pub struct MembersPage {
    pub members: Vec<Member>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Withdrawal {
    pub id: String,
    pub subscription_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    pub plan_key: String,
    pub requested_at: String,
    pub refunded_cents: u64,
    #[serde(default)]
    pub completed_at: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WithdrawalStatus {
    #[serde(default)]
    pub available_until: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    pub balance_micros: i64,
    pub added_micros: i64,
    pub spent_micros: i64,
    #[serde(default)]
    pub last_top_up_at: Option<String>,
    #[serde(default)]
    pub remaining_percent: Option<i64>,
    #[serde(default)]
    pub running_low: bool,
    #[serde(default)]
    pub may_run_agent: bool,
    #[serde(default)]
    pub packs: Vec<CreditPack>,
    #[serde(default)]
    pub history: Vec<CreditEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditPack {
    pub key: String,
    pub label: String,
    pub price_cents: i64,
    pub credit_micros: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditEntry {
    pub id: String,
    pub kind: String,
    pub amount_micros: i64,
    pub detail: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub user_id: String,
    pub role: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub github_login: Option<String>,
    #[serde(default)]
    pub email: Option<String>,
    #[serde(default)]
    pub last_seen_at: Option<String>,
    #[serde(default)]
    pub second_factor: Option<bool>,
    /// The person deleted their Fundaia account: the server sends «Cuenta eliminada» as the name
    /// and nothing else about them is theirs to show any more.
    #[serde(default)]
    pub account_deleted: bool,
}

#[derive(Debug, Deserialize)]
pub struct ActivityPage {
    pub activity: Vec<ActivityEntry>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    pub id: String,
    pub summary: String,
    #[serde(default)]
    pub category: String,
    pub at: String,
    pub actor: ActivityActor,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityActor {
    pub id: String,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InvitationsPage {
    pub invitations: Vec<Invitation>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invitation {
    pub id: String,
    pub email: String,
    pub role: String,
    pub status: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentInvitation {
    pub accept_url: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewInvitation {
    pub email: String,
    pub role: String,
}
