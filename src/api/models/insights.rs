use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct NextStep {
    pub tool: String,
    #[serde(default)]
    pub arguments: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct AttentionPage {
    #[serde(default)]
    pub items: Vec<AttentionItem>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AttentionProject {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttentionService {
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AttentionItem {
    pub project: AttentionProject,
    #[serde(default)]
    pub service: Option<AttentionService>,
    pub severity: String,
    pub message: String,
    #[serde(default)]
    pub next: Option<NextStep>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Finding {
    pub severity: String,
    pub message: String,
    #[serde(default)]
    pub next: Option<NextStep>,
}

#[derive(Debug, Deserialize)]
pub struct Diagnosis {
    pub verdict: String,
    pub summary: String,
    #[serde(default)]
    pub findings: Vec<Finding>,
}

#[derive(Debug, Deserialize)]
pub struct DiagnosisPage {
    pub diagnosis: Diagnosis,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceHealth {
    pub name: String,
    pub verdict: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub findings: Vec<Finding>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowHealth {
    #[serde(default)]
    pub failing_workflows: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectHealth {
    pub verdict: String,
    pub summary: String,
    #[serde(default)]
    pub services: Vec<ServiceHealth>,
    #[serde(default)]
    pub workflows: WorkflowHealth,
    #[serde(default)]
    pub pending_approvals: u64,
}

#[derive(Debug, Deserialize)]
pub struct HealthPage {
    pub health: ProjectHealth,
}

#[derive(Debug, Deserialize)]
pub struct ManifestPage {
    pub manifest: serde_json::Value,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub path: String,
    pub reachable: bool,
    #[serde(default)]
    pub status: Option<u16>,
    #[serde(default)]
    pub latency_millis: Option<i64>,
    #[serde(default)]
    pub content_type: Option<String>,
    #[serde(default)]
    pub body_preview: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub hint: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ProbePage {
    pub probe: ProbeResult,
}

#[derive(Debug, Deserialize)]
pub struct WokenPage {
    pub state: String,
}
