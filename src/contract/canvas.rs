use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Canvas {
    pub project_id: String,
    pub environment_id: String,
    pub nodes: Vec<CanvasNode>,
    #[serde(default)]
    pub edges: Vec<CanvasArrow>,
    #[serde(default)]
    pub bounds: Option<CanvasBounds>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasNode {
    pub service_id: String,
    pub service_environment_id: String,
    pub name: String,
    pub slug: String,
    pub kind: String,
    pub state: String,
    pub x: i64,
    pub y: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasArrow {
    pub from: String,
    pub to: String,
    pub from_service_id: String,
    pub to_service_id: String,
    #[serde(default)]
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CanvasBounds {
    pub left: i64,
    pub top: i64,
    pub right: i64,
    pub bottom: i64,
}
