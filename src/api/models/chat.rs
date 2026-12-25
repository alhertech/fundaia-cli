use fundaia_contract::team::{CardGlimpse, ChatChannelGlimpse, ChatReaction, TeamPerson};
use serde::Deserialize;

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatChannel {
    pub id: String,
    pub name: String,
    pub topic: Option<String>,
    pub is_default: bool,
    pub announces: String,
    pub created_at: String,
    pub last_message_at: Option<String>,
    pub archived: bool,
    pub archived_at: Option<String>,
    pub unread: u32,
    pub mentions: u32,
    pub path: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatEvent {
    #[serde(rename = "type")]
    pub kind: String,
    pub tone: String,
    pub title: String,
    pub detail: Option<String>,
    pub path: Option<String>,
    pub service_name: Option<String>,
    pub deployment_number: Option<u64>,
    pub environment: Option<String>,
    pub card_number: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatMessage {
    pub id: String,
    pub seq: u64,
    pub channel_id: String,
    pub kind: String,
    pub body: String,
    pub author: Option<TeamPerson>,
    pub event: Option<ChatEvent>,
    pub thread_root_id: Option<String>,
    pub reply_count: u32,
    pub last_reply_at: Option<String>,
    pub pinned: bool,
    pub edited_at: Option<String>,
    pub deleted: bool,
    pub created_at: String,
    pub reactions: Vec<ChatReaction>,
    pub project_id: Option<String>,
    pub project_name: Option<String>,
    pub channel_name: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatInboxProject {
    pub id: String,
    pub name: String,
    pub unread: u32,
    pub mentions: u32,
    pub last_message_at: Option<String>,
    pub channels: Vec<ChatChannel>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatInbox {
    pub unread: u32,
    pub mentions: u32,
    pub projects: Vec<ChatInboxProject>,
    pub recent_mentions: Vec<ChatMessage>,
    pub people: Vec<TeamPerson>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatViewer {
    pub user_id: String,
    pub is_owner: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatOverview {
    pub project_id: String,
    pub channels: Vec<ChatChannel>,
    pub archived: Vec<ChatChannel>,
    pub members: Vec<TeamPerson>,
    pub unread: u32,
    pub mentions: u32,
    pub reactions: Vec<String>,
    pub announcements: Vec<String>,
    pub viewer: Option<ChatViewer>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChatPage {
    pub channel: ChatChannel,
    pub messages: Vec<ChatMessage>,
    pub has_more: bool,
    pub last_read_seq: u64,
    pub pinned_count: u32,
    pub people: Vec<TeamPerson>,
    pub cards: Vec<CardGlimpse>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChatThread {
    pub channel: ChatChannel,
    pub root: ChatMessage,
    pub replies: Vec<ChatMessage>,
    pub people: Vec<TeamPerson>,
    pub cards: Vec<CardGlimpse>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChatMessageAnswer {
    pub message: ChatMessage,
    pub people: Vec<TeamPerson>,
    pub cards: Vec<CardGlimpse>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChatSearchHit {
    pub message: ChatMessage,
    pub channel: ChatChannelGlimpse,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChatSearch {
    pub query: String,
    pub results: Vec<ChatSearchHit>,
    pub people: Vec<TeamPerson>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ChatChannelAnswer {
    pub channel: ChatChannel,
}
