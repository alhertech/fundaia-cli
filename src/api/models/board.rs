use fundaia_contract::team::{BoardChoice, BoardSummary, CardService, TeamPerson};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BoardCard {
    pub id: String,
    pub number: u64,
    pub reference: String,
    pub title: String,
    pub body: Option<String>,
    pub column: String,
    pub position: u32,
    pub priority: String,
    pub assignee: Option<TeamPerson>,
    pub service: Option<CardService>,
    pub labels: Vec<String>,
    pub due: Option<String>,
    pub overdue: bool,
    pub due_soon: bool,
    pub comment_count: u32,
    pub source_message_id: Option<String>,
    pub closed_by_deployment_id: Option<String>,
    pub created_by: Option<TeamPerson>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub archived: bool,
    pub archived_at: Option<String>,
    pub path: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CardEvent {
    pub kind: String,
    pub actor: Option<TeamPerson>,
    pub actor_kind: String,
    pub sentence: String,
    pub body: Option<String>,
    pub deployment_id: Option<String>,
    pub at: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BoardColumn {
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    pub total: u32,
    pub cards: Vec<BoardCard>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Board {
    pub project_id: String,
    pub columns: Vec<BoardColumn>,
    pub summary: BoardSummary,
    pub filtered: bool,
    pub priorities: Vec<BoardChoice>,
    pub members: Vec<TeamPerson>,
    pub services: Vec<CardService>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BoardCardAnswer {
    pub card: BoardCard,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BoardCardView {
    pub card: BoardCard,
    pub events: Vec<CardEvent>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ArchivedCards {
    pub cards: Vec<BoardCard>,
}
