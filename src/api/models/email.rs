use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailPlan {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub monthly_cents: u64,
    #[serde(default)]
    pub emails_per_month: Option<u64>,
    #[serde(default)]
    pub emails_per_day: Option<u64>,
    #[serde(default)]
    pub domains: Option<u64>,
    #[serde(default)]
    pub overage_cents_per_thousand: Option<u64>,
    #[serde(default)]
    pub retention_days: u32,
    #[serde(default)]
    pub self_serve: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailAllowance {
    #[serde(default)]
    pub emails_per_month: Option<u64>,
    #[serde(default)]
    pub emails_per_day: Option<u64>,
    #[serde(default)]
    pub domains: Option<u64>,
    #[serde(default)]
    pub hard_stop: bool,
    #[serde(default)]
    pub retention_days: u32,
    #[serde(default)]
    pub monthly_ceiling: Option<u64>,
    #[serde(default)]
    pub overage_cents_per_thousand: Option<u64>,
    #[serde(default)]
    pub real_recipients: Option<bool>,
    #[serde(default)]
    pub broadcasts: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PlatformPlan {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailUsage {
    #[serde(default)]
    pub today: u64,
    #[serde(default)]
    pub this_month: u64,
    #[serde(default)]
    pub month_start: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailSubscription {
    #[serde(default)]
    pub workspace_id: String,
    #[serde(default)]
    pub governed: bool,
    #[serde(default)]
    pub plan: Option<EmailPlan>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub tier: Option<String>,
    #[serde(default)]
    pub platform_plan: Option<PlatformPlan>,
    #[serde(default)]
    pub allowance: Option<EmailAllowance>,
    #[serde(default)]
    pub usage: EmailUsage,
    #[serde(default)]
    pub overage: u64,
    #[serde(default)]
    pub subscribed: bool,
    #[serde(default)]
    pub stripe_status: Option<String>,
    #[serde(default)]
    pub period_end: Option<String>,
    #[serde(default)]
    pub stop_notice: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SmtpEndpoint {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct EmailTotals {
    #[serde(default)]
    pub sent: u64,
    #[serde(default)]
    pub delivered: u64,
    #[serde(default)]
    pub bounced: u64,
    #[serde(default)]
    pub complained: u64,
    #[serde(default)]
    pub opened: u64,
    #[serde(default)]
    pub clicked: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailSetup {
    #[serde(default)]
    pub domain_added: bool,
    #[serde(default)]
    pub domain_verified: bool,
    #[serde(default)]
    pub key_created: bool,
    #[serde(default)]
    pub first_email_sent: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboundSmtp {
    pub port25: String,
    #[serde(default)]
    pub checked_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailOverview {
    pub transport: String,
    #[serde(default)]
    pub outbound: Option<OutboundSmtp>,
    #[serde(default)]
    pub receiving: bool,
    #[serde(default)]
    pub smtp: Option<SmtpEndpoint>,
    #[serde(default)]
    pub api_base_url: String,
    #[serde(default)]
    pub subscription: EmailSubscription,
    #[serde(default)]
    pub totals: EmailTotals,
    #[serde(default)]
    pub status_counts: BTreeMap<String, u64>,
    #[serde(default)]
    pub setup: EmailSetup,
    #[serde(default)]
    pub domains: u64,
    #[serde(default)]
    pub keys: u64,
    #[serde(default)]
    pub audiences: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailLink {
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailTag {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailMessage {
    pub id: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
    #[serde(default)]
    pub bcc: Vec<String>,
    #[serde(default)]
    pub reply_to: Vec<String>,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub last_event: Option<String>,
    #[serde(default)]
    pub tags: Vec<EmailTag>,
    #[serde(default)]
    pub broadcast_id: Option<String>,
    #[serde(default)]
    pub template_id: Option<String>,
    #[serde(default)]
    pub domain_id: Option<String>,
    #[serde(default)]
    pub api_key_id: Option<String>,
    #[serde(default)]
    pub open_tracking: bool,
    #[serde(default)]
    pub click_tracking: bool,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub scheduled_at: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub sent_at: Option<String>,
    #[serde(default)]
    pub purged: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailRecipient {
    pub address: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub next_attempt_at: Option<String>,
    #[serde(default)]
    pub last_response: Option<String>,
    #[serde(default)]
    pub remote_host: Option<String>,
    #[serde(default)]
    pub delivered_at: Option<String>,
    #[serde(default)]
    pub opened_at: Option<String>,
    #[serde(default)]
    pub clicked_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailAttachment {
    #[serde(default)]
    pub position: u32,
    pub filename: String,
    #[serde(default)]
    pub content_type: String,
    #[serde(default)]
    pub content_id: Option<String>,
    #[serde(default)]
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailEvent {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub recipient: Option<String>,
    #[serde(default)]
    pub detail: serde_json::Value,
    pub at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailDetail {
    #[serde(flatten)]
    pub message: EmailMessage,
    #[serde(default)]
    pub html: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub message_id_header: Option<String>,
    #[serde(default)]
    pub recipients: Vec<EmailRecipient>,
    #[serde(default)]
    pub attachments: Vec<EmailAttachment>,
    #[serde(default)]
    pub events: Vec<EmailEvent>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailMessagesPage {
    pub messages: Vec<EmailMessage>,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailMessageAnswer {
    pub message: EmailMessage,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailDetailAnswer {
    pub message: EmailDetail,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailDnsRecord {
    #[serde(default)]
    pub purpose: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub priority: Option<u32>,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub found: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailDomain {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub dkim_selector: String,
    #[serde(default)]
    pub return_path: String,
    #[serde(default)]
    pub open_tracking: bool,
    #[serde(default)]
    pub click_tracking: bool,
    #[serde(default)]
    pub tls: String,
    #[serde(default)]
    pub receiving: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub verified_at: Option<String>,
    #[serde(default)]
    pub checked_at: Option<String>,
    #[serde(default)]
    pub next_check_at: Option<String>,
    #[serde(default)]
    pub automated: bool,
    #[serde(default)]
    pub records: Vec<EmailDnsRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailDomainsPage {
    pub domains: Vec<EmailDomain>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailDomainAnswer {
    pub domain: EmailDomain,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PublishedDnsRecord {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SkippedDnsRecord {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DnsPublication {
    #[serde(default)]
    pub reachable: bool,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub created: Vec<PublishedDnsRecord>,
    #[serde(default)]
    pub skipped: Vec<SkippedDnsRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailDnsAnswer {
    pub domain: EmailDomain,
    pub publication: DnsPublication,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailKey {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub token_hint: String,
    #[serde(default)]
    pub permission: String,
    #[serde(default)]
    pub domain_id: Option<String>,
    #[serde(default)]
    pub service_id: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub last_used_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailKeysPage {
    pub keys: Vec<EmailKey>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct CreatedEmailKey {
    pub key: EmailKey,
    pub token: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailConnection {
    pub key: EmailKey,
    #[serde(default)]
    pub variables: Vec<String>,
    #[serde(default)]
    pub revoked_keys: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailAudience {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub contacts: u64,
    #[serde(default)]
    pub subscribed: u64,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailAudiencesPage {
    pub audiences: Vec<EmailAudience>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailAudienceAnswer {
    pub audience: EmailAudience,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailContact {
    pub id: String,
    pub email: String,
    #[serde(default)]
    pub audience_id: String,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub unsubscribed: bool,
    #[serde(default)]
    pub properties: BTreeMap<String, String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailContactsPage {
    pub contacts: Vec<EmailContact>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailContactAnswer {
    pub contact: EmailContact,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SkippedContactLine {
    pub line: u32,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ContactImport {
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub updated: u64,
    #[serde(default)]
    pub skipped: Vec<SkippedContactLine>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailBroadcast {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub audience_id: Option<String>,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub reply_to: Vec<String>,
    #[serde(default)]
    pub preview_text: String,
    #[serde(default)]
    pub html: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub scheduled_at: Option<String>,
    #[serde(default)]
    pub sent_at: Option<String>,
    #[serde(default)]
    pub recipients: u64,
    #[serde(default)]
    pub failure_reason: Option<String>,
    #[serde(default)]
    pub send_again: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub counts: Option<BTreeMap<String, u64>>,
    #[serde(default)]
    pub progress: Option<BroadcastProgress>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastProgress {
    #[serde(default)]
    pub sent: u64,
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub continues_tomorrow: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continues_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continues_at_words: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailBroadcastsPage {
    pub broadcasts: Vec<EmailBroadcast>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailBroadcastAnswer {
    pub broadcast: EmailBroadcast,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BroadcastTest {
    pub email_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TemplateVariable {
    pub key: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub fallback: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailTemplate {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub alias: Option<String>,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub from: Option<String>,
    #[serde(default)]
    pub reply_to: Vec<String>,
    #[serde(default)]
    pub html: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub variables: Vec<TemplateVariable>,
    #[serde(default)]
    pub published: bool,
    #[serde(default)]
    pub has_unpublished_changes: bool,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub published_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailTemplatesPage {
    pub templates: Vec<EmailTemplate>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailTemplateAnswer {
    pub template: EmailTemplate,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TemplatePreview {
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub html: String,
    #[serde(default)]
    pub text: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailWebhook {
    pub id: String,
    pub endpoint: String,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailWebhooksPage {
    pub webhooks: Vec<EmailWebhook>,
    #[serde(default)]
    pub events: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailWebhookAnswer {
    pub webhook: EmailWebhook,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedEmailWebhook {
    pub webhook: EmailWebhook,
    pub signing_secret: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailWebhookDelivery {
    pub id: String,
    #[serde(default)]
    pub event_type: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub next_attempt_at: Option<String>,
    #[serde(default)]
    pub last_status: Option<u16>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub delivered_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailWebhookDeliveriesPage {
    pub deliveries: Vec<EmailWebhookDelivery>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailQueued {
    #[serde(default)]
    pub queued: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceivedEmail {
    pub id: String,
    #[serde(default)]
    pub domain_id: Option<String>,
    #[serde(default)]
    pub envelope_from: String,
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
    #[serde(default)]
    pub reply_to: Vec<String>,
    #[serde(default)]
    pub subject: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub purged: bool,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub html: Option<String>,
    #[serde(default)]
    pub message_id_header: Option<String>,
    #[serde(default)]
    pub attachments: Vec<EmailAttachment>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReceivedEmailsPage {
    pub received: Vec<ReceivedEmail>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReceivedEmailAnswer {
    pub received: ReceivedEmail,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailSuppression {
    pub address: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub message_id: Option<String>,
    #[serde(default)]
    pub detail: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailSuppressionsPage {
    pub suppressions: Vec<EmailSuppression>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailSuppressionAnswer {
    pub suppression: EmailSuppression,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailApiRequest {
    pub seq: u64,
    #[serde(default)]
    pub api_key_id: Option<String>,
    #[serde(default)]
    pub method: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub status: u16,
    #[serde(default)]
    pub user_agent: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EmailRequestsPage {
    pub requests: Vec<EmailApiRequest>,
}
