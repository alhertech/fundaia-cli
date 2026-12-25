use serde::Deserialize;

use super::{enabled_by_default, NamedReference};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogDrain {
    pub name: String,
    #[serde(default)]
    pub kind_label: String,
    #[serde(default)]
    pub endpoint_hint: String,
    #[serde(default)]
    pub secret_hint: Option<String>,
    #[serde(default)]
    pub services: Vec<NamedReference>,
    #[serde(default)]
    pub environments: Vec<NamedReference>,
    #[serde(default)]
    pub include_build: bool,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub delivered_lines: u64,
    #[serde(default)]
    pub last_delivered_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LogDrainsPage {
    pub drains: Vec<LogDrain>,
}

#[derive(Debug, Deserialize)]
pub struct LogDrainPage {
    pub drain: LogDrain,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LogDrainDelivery {
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub delivered: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct LogDrainTestPage {
    pub delivery: LogDrainDelivery,
}
