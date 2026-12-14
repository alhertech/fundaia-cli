use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;

use super::words::{amount_words, standing_cell, treatment_words};
use super::WorkspaceChoice;
use crate::api::client::{ApiClient, InvoicesQuery};
use crate::api::models::invoicing::{InvoiceView, InvoicesPage};
use crate::output::Format;
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;
use crate::render::time;

#[derive(Args)]
pub struct InvoicesArgs {
    #[command(flatten)]
    workspace: WorkspaceChoice,

    /// Cuántas facturas traer, de 1 a 100.
    #[arg(long, value_name = "N", default_value_t = 20, value_parser = clap::value_parser!(u32).range(1..=100))]
    limit: u32,

    /// Sigue desde donde acabó la página anterior, con el valor que ella misma da.
    #[arg(long, value_name = "CURSOR")]
    cursor: Option<String>,
}

#[derive(Subcommand)]
pub enum InvoiceCommand {
    /// Vuelve a mandar el correo de una factura al correo de facturación del
    /// espacio. Solo administradores.
    #[command(alias = "correo")]
    Email(InvoiceEmailArgs),
}

#[derive(Args)]
pub struct InvoiceEmailArgs {
    /// La factura, por el id que da `fundaia billing invoices`.
    #[arg(value_name = "DOCUMENTO")]
    document: String,

    #[command(flatten)]
    workspace: WorkspaceChoice,
}

pub async fn list(client: &ApiClient, args: InvoicesArgs, format: Format) -> Result<()> {
    let workspace = client
        .find_workspace(args.workspace.workspace.as_deref())
        .await?;
    let query = InvoicesQuery {
        limit: Some(args.limit),
        cursor: args.cursor.as_deref(),
    };
    let answer = client.workspace_invoices(&workspace.id, &query).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!();
    println!(
        "  {}",
        sanitise::plain(&workspace.name).style(theme::strong())
    );
    println!();
    invoice_table(&answer.body.documents)
        .print_or("Este espacio no tiene facturas todavía.".style(theme::muted()));
    if let Some(more) = next_page_words(&answer.body, args.workspace.workspace.as_deref()) {
        println!();
        println!("  {}", more.style(theme::muted()));
    }
    println!();
    Ok(())
}

pub async fn run(client: &ApiClient, command: InvoiceCommand, format: Format) -> Result<()> {
    match command {
        InvoiceCommand::Email(args) => email(client, args, format).await,
    }
}

async fn email(client: &ApiClient, args: InvoiceEmailArgs, format: Format) -> Result<()> {
    let workspace = client
        .find_workspace(args.workspace.workspace.as_deref())
        .await?;
    client.email_invoice(&workspace.id, &args.document).await?;
    if format.is_json() {
        return Ok(());
    }
    println!(
        "  {} Correo de la factura en cola.",
        theme::CHECK.style(theme::success())
    );
    Ok(())
}

fn invoice_table(documents: &[InvoiceView]) -> Table {
    let mut table = Table::new(&["número", "fecha", "total", "trato fiscal", "estado", "id"]);
    for document in documents {
        table.push(vec![
            Cell::styled(sanitise::plain(&document.number), theme::strong()),
            Cell::plain(time::madrid_day(&document.issued_at)),
            Cell::plain(amount_words(document.total_micros, &document.currency)),
            Cell::plain(treatment_words(&document.tax_treatment)),
            standing_cell(document.standing()),
            Cell::styled(sanitise::plain(&document.id), theme::muted()),
        ]);
    }
    table
}

fn next_page_words(page: &InvoicesPage, workspace: Option<&str>) -> Option<String> {
    let cursor = page.next_cursor.as_deref()?;
    let named = workspace.map_or_else(String::new, |workspace| {
        let workspace = sanitise::plain(workspace);
        if workspace.contains(char::is_whitespace) {
            format!(" --workspace \"{workspace}\"")
        } else {
            format!(" --workspace {workspace}")
        }
    });
    Some(format!(
        "Hay más. Míralas con fundaia billing invoices{named} --cursor {}",
        sanitise::plain(cursor)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct ListHarness {
        #[command(flatten)]
        args: InvoicesArgs,
    }

    #[derive(Parser)]
    struct InvoiceHarness {
        #[command(subcommand)]
        command: InvoiceCommand,
    }

    fn listed(arguments: &[&str]) -> Result<InvoicesArgs, clap::Error> {
        ListHarness::try_parse_from(std::iter::once("invoices").chain(arguments.iter().copied()))
            .map(|harness| harness.args)
    }

    fn emailed(arguments: &[&str]) -> Result<InvoiceEmailArgs, clap::Error> {
        InvoiceHarness::try_parse_from(
            ["invoice", "email"]
                .into_iter()
                .chain(arguments.iter().copied()),
        )
        .map(|harness| match harness.command {
            InvoiceCommand::Email(args) => args,
        })
    }

    const PAGE: &str = r#"{
        "documents": [
            { "id": "fdc_3", "kind": "invoice", "number": "FA-2026-0003",
              "issuedAt": "2026-11-30T23:30:00.000Z", "paidAt": "2026-11-30T23:31:00.000Z",
              "customer": { "name": "Clínica Norte, S.L.", "email": "facturas@clinica.example.test",
                            "line1": "Calle Mayor 1", "line2": null, "postalCode": "28001",
                            "city": "Madrid", "state": null, "country": "ES",
                            "taxId": { "type": "es_cif", "value": "B12345678" } },
              "lines": [ { "description": "Plan Hobby", "quantity": 1, "baseMicros": 10000000,
                           "vatMicros": 2100000, "vatRatePercent": 21,
                           "periodStart": "2026-11-01T00:00:00.000Z", "periodEnd": "2026-12-01T00:00:00.000Z" } ],
              "baseMicros": 10000000, "vatMicros": 2100000, "totalMicros": 12100000,
              "currency": "eur", "taxTreatment": "domestic",
              "pdfUrl": "https://pay.example.test/invoice/fdc_3.pdf",
              "correctsDocumentId": null, "correctionReason": null, "replacedByDocumentId": null,
              "emailedAt": null, "archived": false },
            { "id": "fdc_2", "kind": "credit_note", "number": "FA-2026-0002",
              "issuedAt": "2026-10-15T10:00:00.000Z", "paidAt": null,
              "customer": { "name": "Ana Pérez", "email": null, "line1": null, "line2": null,
                            "postalCode": null, "city": null, "state": null, "country": "FR",
                            "taxId": null },
              "lines": [], "baseMicros": 10000000, "vatMicros": 0, "totalMicros": 10000000,
              "currency": "eur", "taxTreatment": "eu_business_reverse_charge", "pdfUrl": null,
              "correctsDocumentId": "fdc_1", "correctionReason": "billing_details_change",
              "replacedByDocumentId": null, "emailedAt": "2026-10-15T10:05:00.000Z", "archived": true },
            { "id": "fdc_1", "kind": "invoice", "number": "FA-2026-0001",
              "issuedAt": "2026-10-01T08:00:00.000Z", "paidAt": "2026-10-01T08:00:00.000Z",
              "customer": { "name": "Ana Pérez", "email": null, "line1": null, "line2": null,
                            "postalCode": null, "city": null, "state": null, "country": "FR",
                            "taxId": null },
              "lines": [], "baseMicros": 10000000, "vatMicros": 0, "totalMicros": 10000000,
              "currency": "eur", "taxTreatment": "eu_business_reverse_charge", "pdfUrl": null,
              "correctsDocumentId": null, "correctionReason": null,
              "replacedByDocumentId": "fdc_4", "emailedAt": null, "archived": true }
        ],
        "nextCursor": "fdc_1"
    }"#;

    fn page() -> InvoicesPage {
        serde_json::from_str(PAGE).expect("the invoices the server sends parse")
    }

    fn row(number: &str) -> String {
        theme::silenced(|| invoice_table(&page().documents).rendered())
            .lines()
            .find(|line| line.trim_start().starts_with(number))
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn it_should_ask_for_twenty_invoices_by_default() {
        assert_eq!(listed(&[]).map(|args| args.limit).ok(), Some(20));
    }

    #[test]
    fn it_should_refuse_a_page_of_more_than_a_hundred_invoices() {
        assert!(listed(&["--limit", "101"]).is_err());
    }

    #[test]
    fn it_should_read_the_cursor_of_the_next_page() {
        assert_eq!(
            listed(&["--cursor", "fdc_1"])
                .ok()
                .and_then(|args| args.cursor),
            Some("fdc_1".to_owned())
        );
    }

    #[test]
    fn it_should_read_the_workspace_of_the_invoices() {
        assert_eq!(
            listed(&["--workspace", "clinica-norte"])
                .ok()
                .and_then(|args| args.workspace.workspace),
            Some("clinica-norte".to_owned())
        );
    }

    #[test]
    fn it_should_read_the_document_whose_email_goes_again() {
        assert_eq!(
            emailed(&["fdc_3"]).map(|args| args.document).ok(),
            Some("fdc_3".to_owned())
        );
    }

    #[test]
    fn it_should_refuse_to_email_an_invoice_without_naming_it() {
        assert!(emailed(&[]).is_err());
    }

    #[test]
    fn it_should_show_a_current_invoice_with_its_madrid_date_total_and_treatment() {
        assert_eq!(
            row("FA-2026-0003"),
            "FA-2026-0003 1 dic 2026 12,10 € España vigente fdc_3"
        );
    }

    #[test]
    fn it_should_show_a_credit_note_as_corrective() {
        assert!(row("FA-2026-0002").contains("rectificativa"));
    }

    #[test]
    fn it_should_show_an_invoice_with_a_replacement_as_replaced() {
        assert!(row("FA-2026-0001").contains("sustituida"));
    }

    #[test]
    fn it_should_name_a_reverse_charge_in_the_row() {
        assert!(row("FA-2026-0001").contains("UE, inversión del sujeto pasivo"));
    }

    #[test]
    fn it_should_say_how_to_ask_for_the_next_page() {
        assert_eq!(
            next_page_words(&page(), Some("clinica-norte")),
            Some(
                "Hay más. Míralas con fundaia billing invoices --workspace clinica-norte --cursor fdc_1"
                    .to_owned()
            )
        );
    }

    #[test]
    fn it_should_quote_a_workspace_name_with_spaces_in_the_next_page() {
        assert_eq!(
            next_page_words(&page(), Some("Clínica Norte")),
            Some(
                "Hay más. Míralas con fundaia billing invoices --workspace \"Clínica Norte\" --cursor fdc_1"
                    .to_owned()
            )
        );
    }

    #[test]
    fn it_should_say_nothing_about_a_next_page_on_the_last_one() {
        let last = InvoicesPage::default();
        assert_eq!(next_page_words(&last, None), None);
    }
}
