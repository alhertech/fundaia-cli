use serde::de::IgnoredAny;

use super::team::{encoded, with_query};
use super::*;
use crate::api::models::invoicing::{
    BillingDetailsAnswer, BillingDetailsChange, BillingDetailsChanged, InvoicesPage, Ledger,
    LinkRecipient, WorkspaceLink, WorkspaceLinkEmail,
};

#[derive(Default)]
pub struct InvoicesQuery<'a> {
    pub limit: Option<u32>,
    pub cursor: Option<&'a str>,
}

#[derive(Clone, Copy)]
pub struct LedgerPeriod {
    pub year: u16,
    pub quarter: Option<u8>,
}

fn workspace_of(workspace_id: &str) -> String {
    format!("/api/infra/workspaces/{}", encoded(workspace_id))
}

fn invoices_path(workspace_id: &str, query: &InvoicesQuery<'_>) -> String {
    with_query(
        format!("{}/invoices", workspace_of(workspace_id)),
        &[
            ("limit", query.limit.map(|limit| limit.to_string())),
            ("cursor", query.cursor.map(encoded)),
        ],
    )
}

fn invoice_email_path(workspace_id: &str, document_id: &str) -> String {
    format!(
        "{}/invoices/{}/email",
        workspace_of(workspace_id),
        encoded(document_id)
    )
}

fn billing_details_path(workspace_id: &str) -> String {
    format!("{}/billing/details", workspace_of(workspace_id))
}

fn billing_details_link_path(workspace_id: &str) -> String {
    format!("{}/billing/details/link", workspace_of(workspace_id))
}

fn billing_details_link_email_path(workspace_id: &str) -> String {
    format!("{}/email", billing_details_link_path(workspace_id))
}

fn billing_details_link_preview_path(workspace_id: &str, to: &str) -> String {
    with_query(
        billing_details_link_email_path(workspace_id),
        &[("to", Some(encoded(to)))],
    )
}

fn ledger_path(period: LedgerPeriod) -> String {
    with_query(
        "/api/infra/invoicing/ledger".to_owned(),
        &[
            ("year", Some(period.year.to_string())),
            ("quarter", period.quarter.map(|quarter| quarter.to_string())),
        ],
    )
}

fn ledger_publish_path(year: u16) -> String {
    format!("/api/infra/invoicing/ledger/{year}/publish")
}

impl ApiClient {
    pub async fn workspace_invoices(
        &self,
        workspace_id: &str,
        query: &InvoicesQuery<'_>,
    ) -> Result<Answer<InvoicesPage>> {
        self.get_answer(&invoices_path(workspace_id, query)).await
    }

    pub async fn email_invoice(&self, workspace_id: &str, document_id: &str) -> Result<()> {
        self.post_empty::<IgnoredAny>(&invoice_email_path(workspace_id, document_id))
            .await?;
        Ok(())
    }

    pub async fn billing_details(
        &self,
        workspace_id: &str,
    ) -> Result<Answer<BillingDetailsAnswer>> {
        self.get_answer(&billing_details_path(workspace_id)).await
    }

    pub async fn change_billing_details(
        &self,
        workspace_id: &str,
        change: &BillingDetailsChange,
    ) -> Result<Answer<BillingDetailsChanged>> {
        self.answer(
            Method::PUT,
            &billing_details_path(workspace_id),
            Some(change),
        )
        .await
    }

    pub async fn billing_details_link(&self, workspace_id: &str) -> Result<Answer<WorkspaceLink>> {
        self.post_answer(
            &billing_details_link_path(workspace_id),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn billing_details_link_preview(
        &self,
        workspace_id: &str,
        to: &str,
    ) -> Result<Answer<WorkspaceLinkEmail>> {
        self.get_answer(&billing_details_link_preview_path(workspace_id, to))
            .await
    }

    pub async fn send_billing_details_link(
        &self,
        workspace_id: &str,
        to: &str,
    ) -> Result<Answer<WorkspaceLinkEmail>> {
        self.post_answer(
            &billing_details_link_email_path(workspace_id),
            &LinkRecipient { to: to.to_owned() },
        )
        .await
    }

    pub async fn invoicing_ledger(&self, period: LedgerPeriod) -> Result<Answer<Ledger>> {
        self.get_answer(&ledger_path(period)).await
    }

    pub async fn publish_invoicing_ledger(&self, year: u16) -> Result<()> {
        self.post_empty::<IgnoredAny>(&ledger_publish_path(year))
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_ask_for_a_page_of_invoices_after_a_cursor() {
        assert_eq!(
            invoices_path(
                "wsp_1",
                &InvoicesQuery {
                    limit: Some(20),
                    cursor: Some("fdc_9"),
                }
            ),
            "/api/infra/workspaces/wsp%5F1/invoices?limit=20&cursor=fdc%5F9"
        );
    }

    #[test]
    fn it_should_ask_for_the_first_page_of_invoices_without_a_query() {
        assert_eq!(
            invoices_path("wsp_1", &InvoicesQuery::default()),
            "/api/infra/workspaces/wsp%5F1/invoices"
        );
    }

    #[test]
    fn it_should_send_an_invoice_again_by_its_document_id() {
        assert_eq!(
            invoice_email_path("wsp_1", "fdc_1"),
            "/api/infra/workspaces/wsp%5F1/invoices/fdc%5F1/email"
        );
    }

    #[test]
    fn it_should_read_the_billing_details_of_a_workspace() {
        assert_eq!(
            billing_details_path("wsp_1"),
            "/api/infra/workspaces/wsp%5F1/billing/details"
        );
    }

    #[test]
    fn it_should_ask_for_the_link_of_a_workspace() {
        assert_eq!(
            billing_details_link_path("wsp_1"),
            "/api/infra/workspaces/wsp%5F1/billing/details/link"
        );
    }

    #[test]
    fn it_should_send_the_link_email_to_its_own_path() {
        assert_eq!(
            billing_details_link_email_path("wsp_1"),
            "/api/infra/workspaces/wsp%5F1/billing/details/link/email"
        );
    }

    #[test]
    fn it_should_ask_for_the_preview_with_the_address_escaped() {
        assert!(
            billing_details_link_preview_path("wsp_1", "ana@empresa.example")
                .ends_with("/link/email?to=ana%40empresa%2Eexample")
        );
    }

    #[test]
    fn it_should_ask_for_the_ledger_of_one_quarter() {
        assert_eq!(
            ledger_path(LedgerPeriod {
                year: 2026,
                quarter: Some(4),
            }),
            "/api/infra/invoicing/ledger?year=2026&quarter=4"
        );
    }

    #[test]
    fn it_should_ask_for_the_ledger_of_a_whole_year() {
        assert_eq!(
            ledger_path(LedgerPeriod {
                year: 2026,
                quarter: None,
            }),
            "/api/infra/invoicing/ledger?year=2026"
        );
    }

    #[test]
    fn it_should_publish_the_ledger_of_a_year() {
        assert_eq!(
            ledger_publish_path(2026),
            "/api/infra/invoicing/ledger/2026/publish"
        );
    }
}
