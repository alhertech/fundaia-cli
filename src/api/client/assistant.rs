use serde::de::IgnoredAny;

use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum AssistantEvent {
    Conversation(String),
    Text(String),
    Tool(AssistantStep),
    Proposal(AssistantProposal),
    Usage(AssistantUsage),
    Failed { code: String, message: String },
    Done { status: String },
}

#[derive(serde::Deserialize)]
struct TextData {
    delta: String,
}

#[derive(serde::Deserialize)]
struct StepData {
    step: AssistantStep,
}

#[derive(serde::Deserialize)]
struct ProposalData {
    proposal: AssistantProposal,
}

#[derive(serde::Deserialize)]
struct UsageData {
    usage: AssistantUsage,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConversationData {
    conversation_id: String,
}

#[derive(serde::Deserialize, Default)]
struct FailureData {
    #[serde(default)]
    code: String,
    #[serde(default)]
    message: String,
}

#[derive(serde::Deserialize)]
struct DoneData {
    #[serde(default)]
    status: String,
}

fn event_name(frame: &str) -> Option<&str> {
    frame
        .lines()
        .find_map(|line| line.strip_prefix("event:"))
        .map(str::trim)
}

pub fn assistant_event_of(frame: &str) -> Option<AssistantEvent> {
    let name = event_name(frame)?;
    let data = payload_of(frame)?;
    match name {
        "conversation" => serde_json::from_str::<ConversationData>(&data)
            .ok()
            .map(|parsed| AssistantEvent::Conversation(parsed.conversation_id)),
        "text" => serde_json::from_str::<TextData>(&data)
            .ok()
            .map(|parsed| AssistantEvent::Text(parsed.delta)),
        "tool" => serde_json::from_str::<StepData>(&data)
            .ok()
            .map(|parsed| AssistantEvent::Tool(parsed.step)),
        "proposal" => serde_json::from_str::<ProposalData>(&data)
            .ok()
            .map(|parsed| AssistantEvent::Proposal(parsed.proposal)),
        "usage" => serde_json::from_str::<UsageData>(&data)
            .ok()
            .map(|parsed| AssistantEvent::Usage(parsed.usage)),
        "error" => {
            let parsed = serde_json::from_str::<FailureData>(&data).unwrap_or_default();
            Some(AssistantEvent::Failed {
                code: parsed.code,
                message: parsed.message,
            })
        }
        "done" => serde_json::from_str::<DoneData>(&data)
            .ok()
            .map(|parsed| AssistantEvent::Done {
                status: parsed.status,
            }),
        _ => None,
    }
}

impl ApiClient {
    pub async fn assistant_conversations(&self) -> Result<Answer<AssistantConversationsPage>> {
        self.get_answer("/api/infra/assistant/conversations").await
    }

    pub async fn assistant_conversation(&self, id: &str) -> Result<Answer<IgnoredAny>> {
        self.get_answer(&format!(
            "/api/infra/assistant/conversations/{}",
            escaped(id)
        ))
        .await
    }

    pub async fn start_conversation(
        &self,
        project_id: Option<&str>,
        service_environment_id: Option<&str>,
    ) -> Result<AssistantConversation> {
        let mut body = serde_json::Map::new();
        if let Some(id) = project_id {
            body.insert("projectId".to_owned(), id.into());
        }
        if let Some(id) = service_environment_id {
            body.insert("serviceEnvironmentId".to_owned(), id.into());
        }
        Ok(self
            .post::<AssistantConversationAnswer, _>("/api/infra/assistant/conversations", &body)
            .await?
            .conversation)
    }

    pub async fn ask_assistant(
        &self,
        conversation_id: &str,
        text: &str,
        on_event: impl FnMut(AssistantEvent),
    ) -> Result<()> {
        self.post_events(
            &format!(
                "/api/infra/assistant/conversations/{}/messages",
                escaped(conversation_id)
            ),
            &serde_json::json!({ "text": text }),
            on_event,
        )
        .await
    }

    pub async fn decide_proposal(
        &self,
        conversation_id: &str,
        proposal_id: &str,
        confirm: bool,
        on_event: impl FnMut(AssistantEvent),
    ) -> Result<()> {
        self.post_events(
            &format!(
                "/api/infra/assistant/conversations/{}/proposals/{}/{}",
                escaped(conversation_id),
                escaped(proposal_id),
                if confirm { "confirm" } else { "dismiss" }
            ),
            &serde_json::json!({}),
            on_event,
        )
        .await
    }

    pub async fn search(
        &self,
        query: &str,
        kinds: &[String],
        limit: Option<u32>,
    ) -> Result<Answer<SearchPage>> {
        let mut path = format!("/api/infra/search?q={}", escaped(query));
        if !kinds.is_empty() {
            path.push_str(&format!("&kind={}", escaped(&kinds.join(","))));
        }
        if let Some(limit) = limit {
            path.push_str(&format!("&limit={limit}"));
        }
        self.get_answer(&path).await
    }

    async fn post_events(
        &self,
        path: &str,
        body: &serde_json::Value,
        mut on_event: impl FnMut(AssistantEvent),
    ) -> Result<()> {
        let response = self
            .unbounded_request(Method::POST, path, Some(body))
            .header("accept", "text/event-stream")
            .send()
            .await?;

        if !response.status().is_success() {
            Self::check(response).await?;
            return Ok(());
        }

        let mut stream = response.bytes_stream();
        let mut pending: Vec<u8> = Vec::new();
        while let Some(chunk) = stream.next().await {
            pending.extend_from_slice(&chunk?);
            let _ = hand_over_events(&mut pending, &mut |frame: &str| {
                if let Some(event) = assistant_event_of(frame) {
                    on_event(event);
                }
                ControlFlow::Continue(())
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_read_a_text_delta() {
        assert_eq!(
            assistant_event_of("event: text\ndata: {\"delta\":\"Hola\"}\n\n"),
            Some(AssistantEvent::Text("Hola".to_owned()))
        );
    }

    #[test]
    fn it_should_read_the_end_of_an_answer() {
        assert_eq!(
            assistant_event_of(
                "event: done\ndata: {\"status\":\"awaiting\",\"messageId\":null}\n\n"
            ),
            Some(AssistantEvent::Done {
                status: "awaiting".to_owned()
            })
        );
    }

    #[test]
    fn it_should_read_a_failure() {
        assert_eq!(
            assistant_event_of(
                "event: error\ndata: {\"code\":\"forbidden\",\"message\":\"Sin saldo\"}\n\n"
            ),
            Some(AssistantEvent::Failed {
                code: "forbidden".to_owned(),
                message: "Sin saldo".to_owned()
            })
        );
    }

    #[test]
    fn it_should_ignore_an_event_it_does_not_know() {
        assert_eq!(assistant_event_of("event: novedad\ndata: {}\n\n"), None);
    }

    #[test]
    fn it_should_ignore_a_frame_without_a_name() {
        assert_eq!(assistant_event_of("retry: 3000\n\n"), None);
    }
}
