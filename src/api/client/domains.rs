use super::*;
use crate::api::models::dns::AddedDomain;

impl ApiClient {
    pub async fn domains(&self, service_environment_id: &str) -> Result<Vec<Domain>> {
        Ok(self
            .get::<DomainsPage>(&format!(
                "/api/infra/services/{service_environment_id}/domains"
            ))
            .await?
            .domains)
    }

    pub async fn add_domain(
        &self,
        service_environment_id: &str,
        host: Option<&str>,
        automate: bool,
    ) -> Result<Answer<AddedDomain>> {
        self.post_answer(
            &format!("/api/infra/services/{service_environment_id}/domains"),
            &new_domain_body(host, automate),
        )
        .await
    }

    pub async fn remove_domain(&self, domain_id: &str) -> Result<Deletion> {
        self.delete_answered(&format!("/api/infra/domains/{domain_id}"))
            .await
    }

    pub async fn verify_domain(&self, domain_id: &str) -> Result<Domain> {
        #[derive(serde::Deserialize)]
        struct Verified {
            domain: Domain,
        }

        Ok(self
            .post_empty::<Verified>(&format!("/api/infra/domains/{domain_id}/verify"))
            .await?
            .domain)
    }
}

fn new_domain_body(host: Option<&str>, automate: bool) -> serde_json::Value {
    let mut body = serde_json::Map::new();
    if let Some(host) = host {
        body.insert("host".to_owned(), host.into());
    }
    if automate {
        body.insert("automate".to_owned(), true.into());
    }
    body.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_ask_the_platform_to_create_the_records_when_told_to() {
        assert_eq!(
            new_domain_body(Some("app.example.test"), true),
            serde_json::json!({ "host": "app.example.test", "automate": true })
        );
    }

    #[test]
    fn it_should_send_the_same_body_as_before_without_auto() {
        assert_eq!(
            new_domain_body(Some("app.example.test"), false),
            serde_json::json!({ "host": "app.example.test" })
        );
    }
}
