use super::*;

#[derive(Default)]
pub struct DrainDraft<'a> {
    pub kind: Option<&'a str>,
    pub name: Option<&'a str>,
    pub url: Option<&'a str>,
    pub secret: Option<&'a str>,
    pub host: Option<&'a str>,
    pub dataset: Option<&'a str>,
    pub site: Option<&'a str>,
    pub tenant: Option<&'a str>,
    pub username: Option<&'a str>,
    pub format: Option<&'a str>,
    pub headers: &'a [(String, String)],
    pub services: Option<&'a [String]>,
    pub environments: Option<&'a [String]>,
    pub include_build: Option<bool>,
    pub enabled: Option<bool>,
}

impl ApiClient {
    pub async fn log_drains(&self, project_id: &str) -> Result<Answer<LogDrainsPage>> {
        self.get_answer(&format!("/api/infra/projects/{project_id}/log-drains"))
            .await
    }

    pub async fn create_log_drain(
        &self,
        project_id: &str,
        draft: &DrainDraft<'_>,
    ) -> Result<Answer<LogDrainPage>> {
        self.post_answer(
            &format!("/api/infra/projects/{project_id}/log-drains"),
            &drain_body(draft),
        )
        .await
    }

    pub async fn update_log_drain(
        &self,
        project_id: &str,
        drain: &str,
        draft: &DrainDraft<'_>,
    ) -> Result<Answer<LogDrainPage>> {
        self.answer(
            Method::PATCH,
            &format!(
                "/api/infra/projects/{project_id}/log-drains/{}",
                utf8_percent_encode(drain, NON_ALPHANUMERIC)
            ),
            Some(&drain_body(draft)),
        )
        .await
    }

    pub async fn delete_log_drain(&self, project_id: &str, drain: &str) -> Result<()> {
        self.delete(&format!(
            "/api/infra/projects/{project_id}/log-drains/{}",
            utf8_percent_encode(drain, NON_ALPHANUMERIC)
        ))
        .await
    }

    pub async fn test_log_drain(
        &self,
        project_id: &str,
        drain: &str,
    ) -> Result<Answer<LogDrainTestPage>> {
        self.post_answer(
            &format!(
                "/api/infra/projects/{project_id}/log-drains/{}/test",
                utf8_percent_encode(drain, NON_ALPHANUMERIC)
            ),
            &serde_json::json!({}),
        )
        .await
    }
}

pub fn drain_body(draft: &DrainDraft<'_>) -> serde_json::Value {
    let mut body = serde_json::Map::new();
    let texts = [
        ("kind", draft.kind),
        ("name", draft.name),
        ("url", draft.url),
        ("secret", draft.secret),
        ("host", draft.host),
        ("dataset", draft.dataset),
        ("site", draft.site),
        ("tenant", draft.tenant),
        ("username", draft.username),
        ("format", draft.format),
    ];
    for (key, value) in texts {
        if let Some(value) = value {
            body.insert(key.into(), value.into());
        }
    }
    if !draft.headers.is_empty() {
        let headers: serde_json::Map<String, serde_json::Value> = draft
            .headers
            .iter()
            .map(|(name, value)| (name.clone(), value.clone().into()))
            .collect();
        body.insert("headers".into(), serde_json::Value::Object(headers));
    }
    if let Some(services) = draft.services {
        body.insert("services".into(), services.into());
    }
    if let Some(environments) = draft.environments {
        body.insert("environments".into(), environments.into());
    }
    if let Some(include_build) = draft.include_build {
        body.insert("includeBuild".into(), include_build.into());
    }
    if let Some(enabled) = draft.enabled {
        body.insert("enabled".into(), enabled.into());
    }
    serde_json::Value::Object(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_send_only_what_was_given() {
        let draft = DrainDraft {
            kind: Some("betterstack"),
            secret: Some("tok"),
            ..DrainDraft::default()
        };
        assert_eq!(
            drain_body(&draft),
            serde_json::json!({ "kind": "betterstack", "secret": "tok" })
        );
    }

    #[test]
    fn it_should_send_the_headers_as_an_object() {
        let headers = vec![("Authorization".to_owned(), "Bearer x".to_owned())];
        let draft = DrainDraft {
            headers: &headers,
            ..DrainDraft::default()
        };
        assert_eq!(
            drain_body(&draft),
            serde_json::json!({ "headers": { "Authorization": "Bearer x" } })
        );
    }

    #[test]
    fn it_should_send_a_pause() {
        let draft = DrainDraft {
            enabled: Some(false),
            ..DrainDraft::default()
        };
        assert_eq!(drain_body(&draft), serde_json::json!({ "enabled": false }));
    }
}
