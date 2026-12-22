use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TeamPerson {
    pub id: String,
    pub display_name: String,
    pub github_login: Option<String>,
    pub avatar_url: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatChannelGlimpse {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatReaction {
    pub emoji: String,
    pub count: u32,
    pub mine: bool,
    pub user_ids: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatReadMark {
    pub last_read_seq: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CardGlimpse {
    pub id: String,
    pub number: u64,
    pub reference: String,
    pub title: String,
    pub column: String,
    pub priority: String,
    pub archived: bool,
    pub path: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CardService {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BoardAssigneeCount {
    pub person: Option<TeamPerson>,
    pub open: u32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct BoardSummary {
    pub open: u32,
    pub overdue: u32,
    pub due_soon: u32,
    pub urgent: u32,
    pub unassigned: u32,
    pub done_this_week: u32,
    pub closed_by_deployments: u32,
    pub by_assignee: Vec<BoardAssigneeCount>,
    pub labels: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct BoardChoice {
    pub key: String,
    pub name: String,
}
