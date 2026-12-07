use super::*;

pub struct ForumQuery<'a> {
    pub category: Option<&'a str>,
    pub sort: Option<&'a str>,
    pub search: Option<&'a str>,
    pub page: Option<u32>,
}

fn encoded(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}

pub fn forum_threads_path(query: &ForumQuery<'_>) -> String {
    let mut parts = Vec::new();
    if let Some(category) = query.category {
        parts.push(format!("category={}", encoded(category)));
    }
    if let Some(sort) = query.sort {
        parts.push(format!("sort={}", encoded(sort)));
    }
    if let Some(search) = query.search {
        parts.push(format!("q={}", encoded(search)));
    }
    if let Some(page) = query.page {
        parts.push(format!("page={page}"));
    }
    if parts.is_empty() {
        "/api/infra/forum/threads".to_owned()
    } else {
        format!("/api/infra/forum/threads?{}", parts.join("&"))
    }
}

impl ApiClient {
    pub async fn forum_threads(&self, query: &ForumQuery<'_>) -> Result<Answer<ForumPage>> {
        self.get_answer(&forum_threads_path(query)).await
    }

    pub async fn forum_thread(&self, thread_id: &str) -> Result<Answer<ForumThreadView>> {
        self.get_answer(&format!("/api/infra/forum/threads/{}", encoded(thread_id)))
            .await
    }

    pub async fn open_forum_thread(
        &self,
        body: &serde_json::Value,
    ) -> Result<Answer<ForumThreadAnswer>> {
        self.post_answer("/api/infra/forum/threads", body).await
    }

    pub async fn reply_forum_thread(
        &self,
        thread_id: &str,
        body: &str,
    ) -> Result<Answer<ForumReplyAnswer>> {
        self.post_answer(
            &format!("/api/infra/forum/threads/{}/replies", encoded(thread_id)),
            &serde_json::json!({ "body": body }),
        )
        .await
    }

    pub async fn vote_forum_post(&self, post_id: &str) -> Result<Answer<ForumVoteAnswer>> {
        self.post_answer(
            &format!("/api/infra/forum/posts/{}/vote", encoded(post_id)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn accept_forum_answer(
        &self,
        thread_id: &str,
        reply_id: Option<&str>,
    ) -> Result<Answer<ForumThreadAnswer>> {
        self.answer(
            Method::PUT,
            &format!("/api/infra/forum/threads/{}/accepted", encoded(thread_id)),
            Some(&serde_json::json!({ "replyId": reply_id })),
        )
        .await
    }

    pub async fn moderate_forum_thread(
        &self,
        thread_id: &str,
        body: &serde_json::Value,
    ) -> Result<Answer<ForumThreadAnswer>> {
        self.answer(
            Method::PATCH,
            &format!("/api/infra/forum/threads/{}/moderation", encoded(thread_id)),
            Some(body),
        )
        .await
    }
}
