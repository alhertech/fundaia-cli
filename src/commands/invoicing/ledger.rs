use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use super::words::{amount_words, invoices_words, job_words, treatment_words};
use crate::api::client::{ApiClient, LedgerPeriod};
use crate::api::models::invoicing::{Ledger, LedgerTotals, StuckJob};
use crate::output::Format;
use crate::render::sanitise;
use crate::render::table::{truncate, Cell, Table};
use crate::render::theme;

const LEDGER_CURRENCY: &str = "eur";

const ERROR_WIDTH: usize = 60;

#[derive(Args)]
pub struct LedgerArgs {
    /// El año fiscal en hora de Madrid, como 2026.
    #[arg(long, value_name = "AÑO", value_parser = clap::value_parser!(u16).range(2000..=9999))]
    year: u16,

    /// Solo un trimestre del año, del 1 al 4.
    #[arg(long, value_name = "T", value_parser = clap::value_parser!(u8).range(1..=4))]
    quarter: Option<u8>,

    /// Vuelve a publicar en Drive el registro del año entero, rehecho desde
    /// cero. Queda en cola y lo hace el servidor.
    #[arg(long, conflicts_with = "quarter")]
    publish: bool,
}

pub async fn run(client: &ApiClient, args: LedgerArgs, format: Format) -> Result<()> {
    if args.publish {
        return publish(client, args.year, format).await;
    }
    let period = LedgerPeriod {
        year: args.year,
        quarter: args.quarter,
    };
    let answer = client.invoicing_ledger(period).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_ledger(period, &answer.body);
    Ok(())
}

async fn publish(client: &ApiClient, year: u16, format: Format) -> Result<()> {
    client.publish_invoicing_ledger(year).await?;
    if format.is_json() {
        return Ok(());
    }
    println!(
        "  {} Registro de {year} en cola para publicarse en Drive.",
        theme::CHECK.style(theme::success())
    );
    Ok(())
}

fn print_ledger(period: LedgerPeriod, ledger: &Ledger) {
    println!();
    println!("  {}", period_words(period).style(theme::strong()));
    for (label, value) in summary_lines(ledger) {
        println!("  {} {value}", label.style(theme::muted()));
    }
    if !ledger.totals.by_treatment.is_empty() {
        println!();
        treatment_table(&ledger.totals).print();
    }
    println!();
    println!("  {}", delivery_words(ledger).style(delivery_style(ledger)));
    if !ledger.stuck_jobs.is_empty() {
        println!();
        stuck_table(&ledger.stuck_jobs).print();
    }
    println!();
}

fn period_words(period: LedgerPeriod) -> String {
    match period.quarter {
        Some(quarter) => format!("Registro {}, T{quarter}", period.year),
        None => format!("Registro {}", period.year),
    }
}

fn summary_lines(ledger: &Ledger) -> Vec<(&'static str, String)> {
    let totals = &ledger.totals;
    vec![
        ("documentos ", invoices_words(ledger.documents.len())),
        (
            "base       ",
            amount_words(totals.base_micros, LEDGER_CURRENCY),
        ),
        (
            "IVA        ",
            amount_words(totals.vat_micros, LEDGER_CURRENCY),
        ),
        (
            "total      ",
            amount_words(totals.total_micros, LEDGER_CURRENCY),
        ),
        ("comisiones ", fees_words(ledger)),
    ]
}

fn fees_words(ledger: &Ledger) -> String {
    format!(
        "{} + {} de IVA, de Stripe ({})",
        amount_words(ledger.totals.fees_micros, LEDGER_CURRENCY),
        amount_words(ledger.totals.fees_vat_micros, LEDGER_CURRENCY),
        charges_words(ledger.fees.len())
    )
}

fn charges_words(count: usize) -> String {
    if count == 1 {
        "1 cargo".to_owned()
    } else {
        format!("{count} cargos")
    }
}

fn treatment_table(totals: &LedgerTotals) -> Table {
    let mut table = Table::new(&["trato fiscal", "base", "IVA", "total"]);
    for (treatment, amounts) in &totals.by_treatment {
        table.push(vec![
            Cell::styled(treatment_words(treatment), theme::strong()),
            Cell::plain(amount_words(amounts.base_micros, LEDGER_CURRENCY)),
            Cell::plain(amount_words(amounts.vat_micros, LEDGER_CURRENCY)),
            Cell::plain(amount_words(amounts.total_micros, LEDGER_CURRENCY)),
        ]);
    }
    table
}

fn delivery_words(ledger: &Ledger) -> String {
    let stuck = ledger.stuck_jobs.len();
    match (ledger.pending_jobs, stuck) {
        (0, 0) => "Entrega al día, con todo archivado, enviado y publicado.".to_owned(),
        (pending, 0) => format!("En la entrega hay {} en cola.", tasks_words(pending)),
        (pending, stuck) => format!(
            "En la entrega hay {} en cola, {}.",
            tasks_words(pending),
            stuck_words(stuck)
        ),
    }
}

fn tasks_words(count: u32) -> String {
    if count == 1 {
        "1 tarea".to_owned()
    } else {
        format!("{count} tareas")
    }
}

fn stuck_words(count: usize) -> String {
    if count == 1 {
        "1 atascada".to_owned()
    } else {
        format!("{count} atascadas")
    }
}

fn delivery_style(ledger: &Ledger) -> owo_colors::Style {
    if !ledger.stuck_jobs.is_empty() {
        theme::danger()
    } else if ledger.pending_jobs > 0 {
        theme::warning()
    } else {
        theme::muted()
    }
}

fn stuck_table(jobs: &[StuckJob]) -> Table {
    let mut table = Table::new(&["tarea", "factura", "intentos", "último error"]);
    for job in jobs {
        table.push(vec![
            Cell::styled(job_words(&job.kind), theme::strong()),
            Cell::plain(
                job.document_number
                    .as_deref()
                    .map_or_else(String::new, sanitise::plain),
            ),
            Cell::plain(job.attempts.to_string()),
            Cell::styled(
                job.last_error.as_deref().map_or_else(String::new, |error| {
                    truncate(&sanitise::plain(error), ERROR_WIDTH)
                }),
                theme::danger(),
            ),
        ]);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Harness {
        #[command(flatten)]
        args: LedgerArgs,
    }

    fn parsed(arguments: &[&str]) -> Result<LedgerArgs, clap::Error> {
        Harness::try_parse_from(std::iter::once("ledger").chain(arguments.iter().copied()))
            .map(|harness| harness.args)
    }

    const LEDGER: &str = r#"{
        "documents": [
            { "id": "fdc_3", "kind": "invoice", "number": "FA-2026-0003",
              "issuedAt": "2026-11-30T23:30:00.000Z", "paidAt": null, "customer": null, "lines": [],
              "baseMicros": 10000000, "vatMicros": 2100000, "totalMicros": 12100000,
              "currency": "eur", "taxTreatment": "domestic", "pdfUrl": null,
              "correctsDocumentId": null, "correctionReason": null, "replacedByDocumentId": null,
              "emailedAt": null, "archived": false },
            { "id": "fdc_2", "kind": "invoice", "number": "FA-2026-0002",
              "issuedAt": "2026-10-15T10:00:00.000Z", "paidAt": null, "customer": null, "lines": [],
              "baseMicros": 30000000, "vatMicros": 0, "totalMicros": 30000000,
              "currency": "eur", "taxTreatment": "eu_business_reverse_charge", "pdfUrl": null,
              "correctsDocumentId": null, "correctionReason": null, "replacedByDocumentId": null,
              "emailedAt": null, "archived": true }
        ],
        "fees": [
            { "id": "fee_1", "kind": "payment_fee", "occurredAt": "2026-11-30T23:31:00.000Z",
              "description": "Stripe processing fees", "amountMicros": 420000, "vatMicros": 88200,
              "sourceId": "txn_1" }
        ],
        "totals": {
            "baseMicros": 40000000, "vatMicros": 2100000, "totalMicros": 42100000,
            "byTreatment": {
                "domestic": { "baseMicros": 10000000, "vatMicros": 2100000, "totalMicros": 12100000 },
                "eu_business_reverse_charge": { "baseMicros": 30000000, "vatMicros": 0, "totalMicros": 30000000 }
            },
            "feesMicros": 420000, "feesVatMicros": 88200
        },
        "pendingJobs": 2,
        "stuckJobs": [
            { "id": "ijb_1", "kind": "archive_pdf", "documentNumber": "FA-2026-0003", "attempts": 7,
              "lastError": "rclone: directory not found" }
        ]
    }"#;

    fn ledger() -> Ledger {
        serde_json::from_str(LEDGER).expect("the ledger the server sends parses")
    }

    fn line(label: &str) -> String {
        summary_lines(&ledger())
            .into_iter()
            .find(|(name, _)| name.trim() == label)
            .map(|(_, value)| value)
            .unwrap_or_default()
    }

    fn row_of(table: impl FnOnce() -> Table, first: &str) -> String {
        theme::silenced(|| table().rendered())
            .lines()
            .find(|line| line.trim_start().starts_with(first))
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn it_should_need_a_year() {
        assert!(parsed(&[]).is_err());
    }

    #[test]
    fn it_should_read_the_quarter_of_the_year() {
        assert_eq!(
            parsed(&["--year", "2026", "--quarter", "4"])
                .ok()
                .and_then(|args| args.quarter),
            Some(4)
        );
    }

    #[test]
    fn it_should_refuse_a_fifth_quarter() {
        assert!(parsed(&["--year", "2026", "--quarter", "5"]).is_err());
    }

    #[test]
    fn it_should_refuse_to_publish_a_single_quarter() {
        assert!(parsed(&["--year", "2026", "--quarter", "4", "--publish"]).is_err());
    }

    #[test]
    fn it_should_read_the_order_to_publish_the_year() {
        assert!(parsed(&["--year", "2026", "--publish"]).is_ok_and(|args| args.publish));
    }

    #[test]
    fn it_should_name_the_quarter_in_the_heading() {
        assert_eq!(
            period_words(LedgerPeriod {
                year: 2026,
                quarter: Some(4),
            }),
            "Registro 2026, T4"
        );
    }

    #[test]
    fn it_should_show_the_vat_of_the_period() {
        assert_eq!(line("IVA"), "2,10 €");
    }

    #[test]
    fn it_should_show_the_total_of_the_period() {
        assert_eq!(line("total"), "42,10 €");
    }

    #[test]
    fn it_should_show_the_stripe_fees_with_their_vat() {
        assert_eq!(
            line("comisiones"),
            "0,42 € + 0,09 € de IVA, de Stripe (1 cargo)"
        );
    }

    #[test]
    fn it_should_break_the_totals_down_by_tax_treatment() {
        assert_eq!(
            row_of(|| treatment_table(&ledger().totals), "España"),
            "España 10,00 € 2,10 € 12,10 €"
        );
    }

    #[test]
    fn it_should_show_a_reverse_charge_without_vat() {
        assert_eq!(
            row_of(|| treatment_table(&ledger().totals), "UE"),
            "UE, inversión del sujeto pasivo 30,00 € 0,00 € 30,00 €"
        );
    }

    #[test]
    fn it_should_say_how_many_delivery_tasks_are_queued_and_stuck() {
        assert_eq!(
            delivery_words(&ledger()),
            "En la entrega hay 2 tareas en cola, 1 atascada."
        );
    }

    #[test]
    fn it_should_say_delivery_is_up_to_date_with_nothing_pending() {
        assert_eq!(
            delivery_words(&Ledger::default()),
            "Entrega al día, con todo archivado, enviado y publicado."
        );
    }

    #[test]
    fn it_should_show_a_stuck_task_with_its_invoice_and_last_error() {
        assert_eq!(
            row_of(|| stuck_table(&ledger().stuck_jobs), "guardar"),
            "guardar el PDF en Drive FA-2026-0003 7 rclone: directory not found"
        );
    }
}
