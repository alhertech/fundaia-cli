use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForumVote {
    pub post_id: String,
    #[serde(default)]
    pub kind: String,
    pub voted: bool,
    pub score: i64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ForumVoteAnswer {
    pub vote: ForumVote,
}
