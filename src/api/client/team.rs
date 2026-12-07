use super::*;

#[derive(Default)]
pub struct ChatPageQuery<'a> {
    pub before: Option<&'a str>,
    pub limit: Option<u32>,
}

#[derive(Default)]
pub struct BoardFilter<'a> {
    pub assignee: Option<&'a str>,
    pub label: Option<&'a str>,
    pub service: Option<&'a str>,
    pub search: Option<&'a str>,
}

pub(super) fn encoded(text: &str) -> String {
    utf8_percent_encode(text, NON_ALPHANUMERIC).to_string()
}

pub(super) fn with_query(path: String, parts: &[(&str, Option<String>)]) -> String {
    let given: Vec<String> = parts
        .iter()
        .filter_map(|(key, value)| value.as_ref().map(|value| format!("{key}={value}")))
        .collect();
    if given.is_empty() {
        path
    } else {
        format!("{path}?{}", given.join("&"))
    }
}

fn chat_of(project_id: &str) -> String {
    format!("/api/infra/projects/{}/chat", encoded(project_id))
}

fn channel_of(project_id: &str, channel: &str) -> String {
    format!("{}/channels/{}", chat_of(project_id), encoded(channel))
}

fn message_of(project_id: &str, message_id: &str) -> String {
    format!("{}/messages/{}", chat_of(project_id), encoded(message_id))
}

fn board_of(project_id: &str) -> String {
    format!("/api/infra/projects/{}/board", encoded(project_id))
}

fn card_of(project_id: &str, card: &str) -> String {
    format!("{}/cards/{}", board_of(project_id), encoded(card))
}

pub fn chat_messages_path(project_id: &str, channel: &str, query: &ChatPageQuery<'_>) -> String {
    with_query(
        format!("{}/messages", channel_of(project_id, channel)),
        &[
            ("before", query.before.map(encoded)),
            ("limit", query.limit.map(|limit| limit.to_string())),
        ],
    )
}

pub fn board_path(project_id: &str, filter: &BoardFilter<'_>) -> String {
    with_query(
        board_of(project_id),
        &[
            ("assignee", filter.assignee.map(encoded)),
            ("label", filter.label.map(encoded)),
            ("service", filter.service.map(encoded)),
            ("q", filter.search.map(encoded)),
        ],
    )
}

impl ApiClient {
    pub async fn chat_inbox(&self) -> Result<Answer<ChatInbox>> {
        self.get_answer("/api/infra/chat").await
    }

    pub async fn chat_overview(&self, project_id: &str) -> Result<Answer<ChatOverview>> {
        self.get_answer(&chat_of(project_id)).await
    }

    pub async fn chat_messages(
        &self,
        project_id: &str,
        channel: &str,
        query: &ChatPageQuery<'_>,
    ) -> Result<Answer<ChatPage>> {
        self.get_answer(&chat_messages_path(project_id, channel, query))
            .await
    }

    pub async fn chat_thread(
        &self,
        project_id: &str,
        message_id: &str,
    ) -> Result<Answer<ChatThread>> {
        self.get_answer(&message_of(project_id, message_id)).await
    }

    pub async fn search_chat(&self, project_id: &str, words: &str) -> Result<Answer<ChatSearch>> {
        self.get_answer(&format!(
            "{}/search?q={}",
            chat_of(project_id),
            encoded(words)
        ))
        .await
    }

    pub async fn post_chat_message(
        &self,
        project_id: &str,
        channel: &str,
        body: &str,
        thread_root_id: Option<&str>,
    ) -> Result<Answer<ChatMessageAnswer>> {
        let mut fields = serde_json::Map::new();
        fields.insert("body".into(), body.into());
        if let Some(root) = thread_root_id {
            fields.insert("threadRootId".into(), root.into());
        }
        self.post_answer(
            &format!("{}/messages", channel_of(project_id, channel)),
            &serde_json::Value::Object(fields),
        )
        .await
    }

    pub async fn change_chat_message(
        &self,
        project_id: &str,
        message_id: &str,
        change: &serde_json::Value,
    ) -> Result<Answer<ChatMessageAnswer>> {
        self.answer(
            Method::PATCH,
            &message_of(project_id, message_id),
            Some(change),
        )
        .await
    }

    pub async fn delete_chat_message(
        &self,
        project_id: &str,
        message_id: &str,
    ) -> Result<Answer<ChatMessageAnswer>> {
        self.answer(
            Method::DELETE,
            &message_of(project_id, message_id),
            None::<&()>,
        )
        .await
    }

    pub async fn react_to_chat_message(
        &self,
        project_id: &str,
        message_id: &str,
        emoji: &str,
    ) -> Result<Answer<ChatMessageAnswer>> {
        self.post_answer(
            &format!("{}/reactions", message_of(project_id, message_id)),
            &serde_json::json!({ "emoji": emoji }),
        )
        .await
    }

    pub async fn mark_chat_read(
        &self,
        project_id: &str,
        channel: &str,
        message_id: Option<&str>,
    ) -> Result<Answer<ChatReadMark>> {
        let body = message_id.map_or_else(
            || serde_json::json!({}),
            |id| serde_json::json!({ "messageId": id }),
        );
        self.answer(
            Method::PUT,
            &format!("{}/read", channel_of(project_id, channel)),
            Some(&body),
        )
        .await
    }

    pub async fn create_chat_channel(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<ChatChannelAnswer>> {
        self.post_answer(&format!("{}/channels", chat_of(project_id)), fields)
            .await
    }

    pub async fn change_chat_channel(
        &self,
        project_id: &str,
        channel: &str,
        change: &serde_json::Value,
    ) -> Result<Answer<ChatChannelAnswer>> {
        self.answer(
            Method::PATCH,
            &channel_of(project_id, channel),
            Some(change),
        )
        .await
    }

    pub async fn board(&self, project_id: &str, filter: &BoardFilter<'_>) -> Result<Answer<Board>> {
        self.get_answer(&board_path(project_id, filter)).await
    }

    pub async fn archived_cards(&self, project_id: &str) -> Result<Answer<ArchivedCards>> {
        self.get_answer(&format!("{}/archived", board_of(project_id)))
            .await
    }

    pub async fn board_card(&self, project_id: &str, card: &str) -> Result<Answer<BoardCardView>> {
        self.get_answer(&card_of(project_id, card)).await
    }

    pub async fn create_card(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<BoardCardAnswer>> {
        self.post_answer(&format!("{}/cards", board_of(project_id)), fields)
            .await
    }

    pub async fn change_card(
        &self,
        project_id: &str,
        card: &str,
        change: &serde_json::Value,
    ) -> Result<Answer<BoardCardAnswer>> {
        self.answer(Method::PATCH, &card_of(project_id, card), Some(change))
            .await
    }

    pub async fn archive_card(
        &self,
        project_id: &str,
        card: &str,
    ) -> Result<Answer<BoardCardAnswer>> {
        self.answer(Method::DELETE, &card_of(project_id, card), None::<&()>)
            .await
    }

    pub async fn comment_card(
        &self,
        project_id: &str,
        card: &str,
        body: &str,
    ) -> Result<Answer<BoardCardView>> {
        self.post_answer(
            &format!("{}/comments", card_of(project_id, card)),
            &serde_json::json!({ "body": body }),
        )
        .await
    }
}
