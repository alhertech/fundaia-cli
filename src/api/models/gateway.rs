use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayRulesPage {
    #[serde(default)]
    pub redirects: Vec<GatewayRedirect>,
    #[serde(default)]
    pub headers: Vec<GatewayHeader>,
    #[serde(default)]
    pub cors: Option<GatewayCors>,
    #[serde(default)]
    pub routes: Vec<GatewayRoute>,
    #[serde(default)]
    pub error_pages: GatewayErrorPages,
    #[serde(default)]
    pub waiting_page: GatewayWaitingPage,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GatewayRedirect {
    pub from: String,
    pub to: String,
    pub status: u16,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GatewayHeader {
    pub name: String,
    pub value: String,
    #[serde(default, rename = "override")]
    pub replaces: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayCors {
    #[serde(default)]
    pub origins: Vec<String>,
    #[serde(default)]
    pub methods: Vec<String>,
    #[serde(default)]
    pub headers: Vec<String>,
    #[serde(default)]
    pub credentials: bool,
    #[serde(default)]
    pub max_age_seconds: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayRoute {
    pub prefix: String,
    pub service_id: String,
    #[serde(default)]
    pub service: Option<GatewayRouteTarget>,
    #[serde(default)]
    pub strip_prefix: bool,
    #[serde(default)]
    pub broken: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GatewayRouteTarget {
    pub name: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct GatewayErrorPages {
    #[serde(default, rename = "502")]
    pub bad_gateway: Option<String>,
    #[serde(default, rename = "503")]
    pub unavailable: Option<String>,
    #[serde(default, rename = "504")]
    pub timeout: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct GatewayWaitingPage {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub html: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GatewayRulePreview {
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub headers: Vec<GatewayPreviewHeader>,
    pub summary: String,
}

#[derive(Debug, Deserialize)]
pub struct GatewayPreviewHeader {
    pub name: String,
    pub value: String,
}
