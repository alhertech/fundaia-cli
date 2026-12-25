use serde::Deserialize;

use super::enabled_by_default;

#[derive(Debug, Deserialize)]
pub struct WebhooksPage {
    pub webhooks: Vec<Webhook>,
    #[serde(default)]
    pub events: Vec<serde::de::IgnoredAny>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Webhook {
    pub name: String,
    pub format: String,
    pub url_hint: String,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    #[serde(default)]
    pub last_delivery: Option<WebhookDelivery>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WebhookDelivery {
    pub at: String,
    #[serde(default)]
    pub delivered: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedWebhook {
    pub webhook: Webhook,
    pub signing_secret: String,
}

#[derive(Debug, Deserialize)]
pub struct WebhookPage {
    pub webhook: Webhook,
}

#[derive(Debug, Deserialize)]
pub struct WebhookTestPage {
    pub delivery: WebhookDelivery,
}
