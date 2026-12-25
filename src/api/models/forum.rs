use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumAuthor {
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub team: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumThread {
    pub id: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub category: String,
    pub title: String,
    #[serde(default)]
    pub body: Option<String>,
    pub author: ForumAuthor,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub last_activity_at: String,
    #[serde(default)]
    pub reply_count: u32,
    #[serde(default)]
    pub score: i64,
    #[serde(default)]
    pub solved: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub voted: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumReply {
    pub id: String,
    #[serde(default)]
    pub body: String,
    pub author: ForumAuthor,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub edited_at: Option<String>,
    #[serde(default)]
    pub score: i64,
    #[serde(default)]
    pub accepted: bool,
    #[serde(default)]
    pub hidden: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumPage {
    pub threads: Vec<ForumThread>,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub has_more: bool,
}

#[derive(Debug, Deserialize)]
pub struct ForumThreadView {
    pub thread: ForumThread,
    #[serde(default)]
    pub replies: Vec<ForumReply>,
}

#[derive(Debug, Deserialize)]
pub struct ForumThreadAnswer {
    pub thread: ForumThread,
}

#[derive(Debug, Deserialize)]
pub struct ForumReplyAnswer {
    pub reply: ForumReply,
    pub thread: ForumThread,
}
