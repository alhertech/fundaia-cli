use super::team::{encoded, with_query};
use super::*;
use crate::api::models::email::*;

#[derive(Default)]
pub struct EmailFilter<'a> {
    pub status: Option<&'a str>,
    pub search: Option<&'a str>,
    pub before: Option<&'a str>,
    pub limit: Option<u32>,
}

#[derive(Default)]
pub struct EmailPage<'a> {
    pub search: Option<&'a str>,
    pub before: Option<&'a str>,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
}

impl EmailPage<'_> {
    fn query(&self) -> [(&'static str, Option<String>); 4] {
        [
            ("search", self.search.map(encoded)),
            ("before", self.before.map(encoded)),
            ("offset", self.offset.map(|offset| offset.to_string())),
            ("limit", self.limit.map(|limit| limit.to_string())),
        ]
    }
}

fn email_of(project_id: &str) -> String {
    format!("/api/infra/projects/{}/email", encoded(project_id))
}

fn one_of(project_id: &str, collection: &str, id: &str) -> String {
    format!("{}/{collection}/{}", email_of(project_id), encoded(id))
}

fn attachment_path(project_id: &str, collection: &str, id: &str, position: u32) -> String {
    format!(
        "{}/attachments/{position}",
        one_of(project_id, collection, id)
    )
}

fn workspace_email_of(workspace_id: &str) -> String {
    format!("/api/infra/workspaces/{}/email", encoded(workspace_id))
}

fn email_withdrawal_path(workspace_id: &str) -> String {
    format!("{}/withdrawal", workspace_email_of(workspace_id))
}

fn email_portal_path(workspace_id: &str, project_id: Option<&str>) -> String {
    with_query(
        format!("{}/portal", workspace_email_of(workspace_id)),
        &[("project", project_id.map(encoded))],
    )
}

fn email_messages_path(project_id: &str, filter: &EmailFilter<'_>) -> String {
    with_query(
        format!("{}/messages", email_of(project_id)),
        &[
            ("status", filter.status.map(encoded)),
            ("search", filter.search.map(encoded)),
            ("before", filter.before.map(encoded)),
            ("limit", filter.limit.map(|limit| limit.to_string())),
        ],
    )
}

fn email_collection_path(project_id: &str, collection: &str, page: &EmailPage<'_>) -> String {
    with_query(
        format!("{}/{collection}", email_of(project_id)),
        &page.query(),
    )
}

fn contacts_path(project_id: &str, audience_id: &str, page: &EmailPage<'_>) -> String {
    with_query(
        format!("{}/contacts", one_of(project_id, "audiences", audience_id)),
        &page.query(),
    )
}

impl ApiClient {
    pub async fn email_overview(&self, project_id: &str) -> Result<Answer<EmailOverview>> {
        self.get_answer(&email_of(project_id)).await
    }

    pub async fn email_subscription(
        &self,
        workspace_id: &str,
    ) -> Result<Answer<EmailSubscription>> {
        self.get_answer(&workspace_email_of(workspace_id)).await
    }

    pub async fn email_withdrawal_status(&self, workspace_id: &str) -> Result<WithdrawalStatus> {
        self.get(&email_withdrawal_path(workspace_id)).await
    }

    pub async fn email_withdraw(&self, workspace_id: &str) -> Result<Withdrawal> {
        self.post_empty(&email_withdrawal_path(workspace_id)).await
    }

    pub async fn email_portal(
        &self,
        workspace_id: &str,
        project_id: Option<&str>,
    ) -> Result<Answer<EmailLink>> {
        self.post_answer(
            &email_portal_path(workspace_id, project_id),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn emails(
        &self,
        project_id: &str,
        filter: &EmailFilter<'_>,
    ) -> Result<Answer<EmailMessagesPage>> {
        self.get_answer(&email_messages_path(project_id, filter))
            .await
    }

    pub async fn send_email(
        &self,
        project_id: &str,
        body: &serde_json::Value,
        idempotency_key: Option<&str>,
    ) -> Result<Answer<EmailMessageAnswer>> {
        let path = format!("{}/messages", email_of(project_id));
        let mut request = self.request(Method::POST, &path, Some(body));
        if let Some(key) = idempotency_key {
            request = request.header("idempotency-key", key);
        }
        let text = Self::check(request.send().await?).await?;
        let raw: serde_json::Value = serde_json::from_str(&text)
            .with_context(|| format!("could not read the answer from {path}"))?;
        decoded(raw, &path)
    }

    pub async fn email(
        &self,
        project_id: &str,
        email_id: &str,
    ) -> Result<Answer<EmailDetailAnswer>> {
        self.get_answer(&one_of(project_id, "messages", email_id))
            .await
    }

    pub async fn reschedule_email(
        &self,
        project_id: &str,
        email_id: &str,
        at: &str,
    ) -> Result<Answer<EmailMessageAnswer>> {
        self.answer(
            Method::PATCH,
            &one_of(project_id, "messages", email_id),
            Some(&serde_json::json!({ "scheduledAt": at })),
        )
        .await
    }

    pub async fn cancel_email(
        &self,
        project_id: &str,
        email_id: &str,
    ) -> Result<Answer<EmailMessageAnswer>> {
        self.post_answer(
            &format!("{}/cancel", one_of(project_id, "messages", email_id)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn email_domains(&self, project_id: &str) -> Result<Answer<EmailDomainsPage>> {
        self.get_answer(&format!("{}/domains", email_of(project_id)))
            .await
    }

    pub async fn add_email_domain(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<EmailDomainAnswer>> {
        self.post_answer(&format!("{}/domains", email_of(project_id)), fields)
            .await
    }

    pub async fn email_domain(
        &self,
        project_id: &str,
        domain: &str,
    ) -> Result<Answer<EmailDomainAnswer>> {
        self.get_answer(&one_of(project_id, "domains", domain))
            .await
    }

    pub async fn change_email_domain(
        &self,
        project_id: &str,
        domain: &str,
        change: &serde_json::Value,
    ) -> Result<Answer<EmailDomainAnswer>> {
        self.answer(
            Method::PATCH,
            &one_of(project_id, "domains", domain),
            Some(change),
        )
        .await
    }

    pub async fn verify_email_domain(
        &self,
        project_id: &str,
        domain: &str,
    ) -> Result<Answer<EmailDomainAnswer>> {
        self.post_answer(
            &format!("{}/verify", one_of(project_id, "domains", domain)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn publish_email_dns(
        &self,
        project_id: &str,
        domain: &str,
    ) -> Result<Answer<EmailDnsAnswer>> {
        self.post_answer(
            &format!("{}/dns", one_of(project_id, "domains", domain)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn remove_email_domain(&self, project_id: &str, domain: &str) -> Result<()> {
        self.delete(&one_of(project_id, "domains", domain)).await
    }

    pub async fn email_keys(&self, project_id: &str) -> Result<Answer<EmailKeysPage>> {
        self.get_answer(&format!("{}/keys", email_of(project_id)))
            .await
    }

    pub async fn create_email_key(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<CreatedEmailKey>> {
        self.post_answer(&format!("{}/keys", email_of(project_id)), fields)
            .await
    }

    pub async fn remove_email_key(&self, project_id: &str, key_id: &str) -> Result<()> {
        self.delete(&one_of(project_id, "keys", key_id)).await
    }

    pub async fn connect_email(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<EmailConnection>> {
        self.post_answer(&format!("{}/connections", email_of(project_id)), fields)
            .await
    }

    pub async fn email_audiences(&self, project_id: &str) -> Result<Answer<EmailAudiencesPage>> {
        self.get_answer(&format!("{}/audiences", email_of(project_id)))
            .await
    }

    pub async fn create_email_audience(
        &self,
        project_id: &str,
        name: &str,
    ) -> Result<Answer<EmailAudienceAnswer>> {
        self.post_answer(
            &format!("{}/audiences", email_of(project_id)),
            &serde_json::json!({ "name": name }),
        )
        .await
    }

    pub async fn rename_email_audience(
        &self,
        project_id: &str,
        audience_id: &str,
        name: &str,
    ) -> Result<Answer<EmailAudienceAnswer>> {
        self.answer(
            Method::PATCH,
            &one_of(project_id, "audiences", audience_id),
            Some(&serde_json::json!({ "name": name })),
        )
        .await
    }

    pub async fn remove_email_audience(&self, project_id: &str, audience_id: &str) -> Result<()> {
        self.delete(&one_of(project_id, "audiences", audience_id))
            .await
    }

    pub async fn email_contacts(
        &self,
        project_id: &str,
        audience_id: &str,
        page: &EmailPage<'_>,
    ) -> Result<Answer<EmailContactsPage>> {
        self.get_answer(&contacts_path(project_id, audience_id, page))
            .await
    }

    pub async fn add_email_contact(
        &self,
        project_id: &str,
        audience_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<EmailContactAnswer>> {
        self.post_answer(
            &format!("{}/contacts", one_of(project_id, "audiences", audience_id)),
            fields,
        )
        .await
    }

    pub async fn change_email_contact(
        &self,
        project_id: &str,
        audience_id: &str,
        contact: &str,
        change: &serde_json::Value,
    ) -> Result<Answer<EmailContactAnswer>> {
        self.answer(
            Method::PATCH,
            &format!(
                "{}/contacts/{}",
                one_of(project_id, "audiences", audience_id),
                encoded(contact)
            ),
            Some(change),
        )
        .await
    }

    pub async fn remove_email_contact(
        &self,
        project_id: &str,
        audience_id: &str,
        contact: &str,
    ) -> Result<()> {
        self.delete(&format!(
            "{}/contacts/{}",
            one_of(project_id, "audiences", audience_id),
            encoded(contact)
        ))
        .await
    }

    pub async fn import_email_contacts(
        &self,
        project_id: &str,
        audience_id: &str,
        csv: &str,
    ) -> Result<Answer<ContactImport>> {
        self.post_answer(
            &format!("{}/import", one_of(project_id, "audiences", audience_id)),
            &serde_json::json!({ "csv": csv }),
        )
        .await
    }

    pub async fn email_broadcasts(&self, project_id: &str) -> Result<Answer<EmailBroadcastsPage>> {
        self.get_answer(&format!("{}/broadcasts", email_of(project_id)))
            .await
    }

    pub async fn create_email_broadcast(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<EmailBroadcastAnswer>> {
        self.post_answer(&format!("{}/broadcasts", email_of(project_id)), fields)
            .await
    }

    pub async fn email_broadcast(
        &self,
        project_id: &str,
        broadcast_id: &str,
    ) -> Result<Answer<EmailBroadcastAnswer>> {
        self.get_answer(&one_of(project_id, "broadcasts", broadcast_id))
            .await
    }

    pub async fn change_email_broadcast(
        &self,
        project_id: &str,
        broadcast_id: &str,
        change: &serde_json::Value,
    ) -> Result<Answer<EmailBroadcastAnswer>> {
        self.answer(
            Method::PATCH,
            &one_of(project_id, "broadcasts", broadcast_id),
            Some(change),
        )
        .await
    }

    pub async fn remove_email_broadcast(&self, project_id: &str, broadcast_id: &str) -> Result<()> {
        self.delete(&one_of(project_id, "broadcasts", broadcast_id))
            .await
    }

    pub async fn send_email_broadcast(
        &self,
        project_id: &str,
        broadcast_id: &str,
        at: Option<&str>,
    ) -> Result<Answer<EmailBroadcastAnswer>> {
        let body = at.map_or_else(
            || serde_json::json!({}),
            |at| serde_json::json!({ "scheduledAt": at }),
        );
        self.post_answer(
            &format!("{}/send", one_of(project_id, "broadcasts", broadcast_id)),
            &body,
        )
        .await
    }

    pub async fn cancel_email_broadcast(
        &self,
        project_id: &str,
        broadcast_id: &str,
    ) -> Result<Answer<EmailBroadcastAnswer>> {
        self.post_answer(
            &format!("{}/cancel", one_of(project_id, "broadcasts", broadcast_id)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn stop_email_broadcast(
        &self,
        project_id: &str,
        broadcast_id: &str,
    ) -> Result<Answer<EmailBroadcastAnswer>> {
        self.post_answer(
            &format!("{}/stop", one_of(project_id, "broadcasts", broadcast_id)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn test_email_broadcast(
        &self,
        project_id: &str,
        broadcast_id: &str,
        to: &str,
    ) -> Result<Answer<BroadcastTest>> {
        self.post_answer(
            &format!("{}/test", one_of(project_id, "broadcasts", broadcast_id)),
            &serde_json::json!({ "to": to }),
        )
        .await
    }

    pub async fn email_templates(&self, project_id: &str) -> Result<Answer<EmailTemplatesPage>> {
        self.get_answer(&format!("{}/templates", email_of(project_id)))
            .await
    }

    pub async fn create_email_template(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<EmailTemplateAnswer>> {
        self.post_answer(&format!("{}/templates", email_of(project_id)), fields)
            .await
    }

    pub async fn email_template(
        &self,
        project_id: &str,
        template: &str,
    ) -> Result<Answer<EmailTemplateAnswer>> {
        self.get_answer(&one_of(project_id, "templates", template))
            .await
    }

    pub async fn change_email_template(
        &self,
        project_id: &str,
        template: &str,
        change: &serde_json::Value,
    ) -> Result<Answer<EmailTemplateAnswer>> {
        self.answer(
            Method::PATCH,
            &one_of(project_id, "templates", template),
            Some(change),
        )
        .await
    }

    pub async fn remove_email_template(&self, project_id: &str, template: &str) -> Result<()> {
        self.delete(&one_of(project_id, "templates", template))
            .await
    }

    pub async fn publish_email_template(
        &self,
        project_id: &str,
        template: &str,
    ) -> Result<Answer<EmailTemplateAnswer>> {
        self.post_answer(
            &format!("{}/publish", one_of(project_id, "templates", template)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn duplicate_email_template(
        &self,
        project_id: &str,
        template: &str,
    ) -> Result<Answer<EmailTemplateAnswer>> {
        self.post_answer(
            &format!("{}/duplicate", one_of(project_id, "templates", template)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn preview_email_template(
        &self,
        project_id: &str,
        template: &str,
        variables: &serde_json::Value,
    ) -> Result<Answer<TemplatePreview>> {
        self.post_answer(
            &format!("{}/preview", one_of(project_id, "templates", template)),
            &serde_json::json!({ "variables": variables }),
        )
        .await
    }

    pub async fn email_webhooks(&self, project_id: &str) -> Result<Answer<EmailWebhooksPage>> {
        self.get_answer(&format!("{}/webhooks", email_of(project_id)))
            .await
    }

    pub async fn create_email_webhook(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<CreatedEmailWebhook>> {
        self.post_answer(&format!("{}/webhooks", email_of(project_id)), fields)
            .await
    }

    pub async fn change_email_webhook(
        &self,
        project_id: &str,
        webhook_id: &str,
        change: &serde_json::Value,
    ) -> Result<Answer<EmailWebhookAnswer>> {
        self.answer(
            Method::PATCH,
            &one_of(project_id, "webhooks", webhook_id),
            Some(change),
        )
        .await
    }

    pub async fn remove_email_webhook(&self, project_id: &str, webhook_id: &str) -> Result<()> {
        self.delete(&one_of(project_id, "webhooks", webhook_id))
            .await
    }

    pub async fn test_email_webhook(
        &self,
        project_id: &str,
        webhook_id: &str,
    ) -> Result<Answer<EmailQueued>> {
        self.post_answer(
            &format!("{}/test", one_of(project_id, "webhooks", webhook_id)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn email_webhook_deliveries(
        &self,
        project_id: &str,
        webhook_id: &str,
        limit: Option<u32>,
    ) -> Result<Answer<EmailWebhookDeliveriesPage>> {
        self.get_answer(&with_query(
            format!("{}/deliveries", one_of(project_id, "webhooks", webhook_id)),
            &[("limit", limit.map(|limit| limit.to_string()))],
        ))
        .await
    }

    pub async fn retry_email_delivery(
        &self,
        project_id: &str,
        webhook_id: &str,
        delivery_id: &str,
    ) -> Result<Answer<EmailQueued>> {
        self.post_answer(
            &format!(
                "{}/deliveries/{}/retry",
                one_of(project_id, "webhooks", webhook_id),
                encoded(delivery_id)
            ),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn received_emails(
        &self,
        project_id: &str,
        page: &EmailPage<'_>,
    ) -> Result<Answer<ReceivedEmailsPage>> {
        self.get_answer(&email_collection_path(project_id, "received", page))
            .await
    }

    pub async fn received_email(
        &self,
        project_id: &str,
        received_id: &str,
    ) -> Result<Answer<ReceivedEmailAnswer>> {
        self.get_answer(&one_of(project_id, "received", received_id))
            .await
    }

    pub async fn received_email_raw(&self, project_id: &str, received_id: &str) -> Result<Vec<u8>> {
        self.file_at(&format!(
            "{}/raw",
            one_of(project_id, "received", received_id)
        ))
        .await
    }

    pub async fn sent_attachment(
        &self,
        project_id: &str,
        email_id: &str,
        position: u32,
    ) -> Result<Vec<u8>> {
        self.file_at(&attachment_path(project_id, "messages", email_id, position))
            .await
    }

    pub async fn received_attachment(
        &self,
        project_id: &str,
        received_id: &str,
        position: u32,
    ) -> Result<Vec<u8>> {
        self.file_at(&attachment_path(
            project_id,
            "received",
            received_id,
            position,
        ))
        .await
    }

    async fn file_at(&self, path: &str) -> Result<Vec<u8>> {
        let response = self.request(Method::GET, path, None::<&()>).send().await?;
        if !response.status().is_success() {
            Self::check(response).await?;
            bail!("the server refused the file");
        }
        Ok(response
            .bytes()
            .await
            .context("could not read the file")?
            .to_vec())
    }

    pub async fn email_suppressions(
        &self,
        project_id: &str,
        page: &EmailPage<'_>,
    ) -> Result<Answer<EmailSuppressionsPage>> {
        self.get_answer(&email_collection_path(project_id, "suppressions", page))
            .await
    }

    pub async fn add_email_suppression(
        &self,
        project_id: &str,
        fields: &serde_json::Value,
    ) -> Result<Answer<EmailSuppressionAnswer>> {
        self.post_answer(&format!("{}/suppressions", email_of(project_id)), fields)
            .await
    }

    pub async fn remove_email_suppression(&self, project_id: &str, address: &str) -> Result<()> {
        self.delete(&one_of(project_id, "suppressions", address))
            .await
    }

    pub async fn email_requests(
        &self,
        project_id: &str,
        page: &EmailPage<'_>,
    ) -> Result<Answer<EmailRequestsPage>> {
        self.get_answer(&email_collection_path(project_id, "requests", page))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_open_the_portal_back_to_the_project_correo_page() {
        assert_eq!(
            email_portal_path("wsp_1", Some("prj_1")),
            "/api/infra/workspaces/wsp%5F1/email/portal?project=prj%5F1"
        );
    }

    #[test]
    fn it_should_open_the_portal_without_a_project_when_none_is_known() {
        assert_eq!(
            email_portal_path("wsp_1", None),
            "/api/infra/workspaces/wsp%5F1/email/portal"
        );
    }

    #[test]
    fn it_should_ask_for_the_emails_of_one_status_before_another() {
        let path = email_messages_path(
            "prj_1",
            &EmailFilter {
                status: Some("bounced"),
                before: Some("eml_9"),
                limit: Some(20),
                ..EmailFilter::default()
            },
        );
        assert_eq!(
            path,
            "/api/infra/projects/prj%5F1/email/messages?status=bounced&before=eml%5F9&limit=20"
        );
    }

    #[test]
    fn it_should_encode_the_words_searched_for() {
        let path = email_collection_path(
            "prj_1",
            "suppressions",
            &EmailPage {
                search: Some("ana@example.org"),
                ..EmailPage::default()
            },
        );
        assert_eq!(
            path,
            "/api/infra/projects/prj%5F1/email/suppressions?search=ana%40example%2Eorg"
        );
    }

    #[test]
    fn it_should_put_an_address_in_the_path_encoded() {
        assert_eq!(
            one_of("prj_1", "suppressions", "ana+test@example.org"),
            "/api/infra/projects/prj%5F1/email/suppressions/ana%2Btest%40example%2Eorg"
        );
    }

    #[test]
    fn it_should_ask_for_an_attachment_by_its_position() {
        assert_eq!(
            attachment_path("prj_1", "received", "emr_1", 2),
            "/api/infra/projects/prj%5F1/email/received/emr%5F1/attachments/2"
        );
    }

    #[test]
    fn it_should_ask_for_the_contacts_of_an_audience() {
        assert_eq!(
            contacts_path("prj_1", "aud_1", &EmailPage::default()),
            "/api/infra/projects/prj%5F1/email/audiences/aud%5F1/contacts"
        );
    }

    #[test]
    fn it_should_ask_for_the_next_page_of_contacts_by_offset() {
        assert_eq!(
            contacts_path(
                "prj_1",
                "aud_1",
                &EmailPage {
                    offset: Some(100),
                    limit: Some(100),
                    ..EmailPage::default()
                }
            ),
            "/api/infra/projects/prj%5F1/email/audiences/aud%5F1/contacts?offset=100&limit=100"
        );
    }
}
