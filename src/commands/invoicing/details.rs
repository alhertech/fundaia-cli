use std::io::{BufRead, IsTerminal, Write};

use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;

use super::words::{amount_words, invoices_words};
use super::WorkspaceChoice;
use crate::api::client::ApiClient;
use crate::api::models::invoicing::{BillingDetails, BillingDetailsChange, Replacement, TaxId};
use crate::commands::assistant::is_yes;
use crate::exit::Refused;
use crate::output::Format;
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;

#[derive(Args)]
pub struct DetailsArgs {
    #[command(subcommand)]
    command: Option<DetailsCommand>,

    #[command(flatten)]
    workspace: WorkspaceChoice,
}

#[derive(Subcommand)]
enum DetailsCommand {
    /// Cambia los datos de facturación del espacio. Solo administradores.
    ///
    /// Las próximas facturas salen con ellos. `--replace` pasa a estos datos
    /// facturas ya emitidas, y cada una recibe una rectificativa y otra nueva;
    /// si con los datos nuevos corresponde menos IVA, se devuelve la
    /// diferencia. Antes de sustituir pregunta, salvo con `--yes`.
    Set(Box<SetDetailsArgs>),

    /// Genera el enlace firmado con el que se rellenan los datos de
    /// facturación del espacio, sin iniciar sesión. Solo un dueño de la
    /// instancia.
    ///
    /// Sin `--email` solo enseña el enlace y no manda nada. Con `--email` y
    /// `--preview` enseña el correo que saldría, sin mandarlo. Con `--email`
    /// a secas manda el correo a esa dirección; antes pregunta, salvo con
    /// `--yes`. El enlace sirve 30 días y no rehace facturas.
    Link(LinkArgs),
}

#[derive(Args)]
struct LinkArgs {
    /// La dirección a la que mandar el enlace.
    #[arg(long, value_name = "CORREO")]
    email: Option<String>,

    /// Enseña el correo que saldría, sin mandarlo.
    #[arg(long, requires = "email")]
    preview: bool,

    /// Manda el correo sin preguntar.
    #[arg(long)]
    yes: bool,

    #[command(flatten)]
    workspace: WorkspaceChoice,
}

#[derive(Args)]
struct SetDetailsArgs {
    /// El nombre o la razón social que sale en la factura.
    #[arg(long, value_name = "NOMBRE")]
    name: String,

    /// El correo al que llegan las facturas.
    #[arg(long, value_name = "CORREO")]
    email: String,

    /// La dirección, con calle y número.
    #[arg(long, value_name = "DIRECCIÓN")]
    line1: String,

    /// Lo que sigue a la dirección, como piso, puerta u oficina.
    #[arg(long, value_name = "DIRECCIÓN")]
    line2: Option<String>,

    /// El código postal.
    #[arg(long, value_name = "CP")]
    postal_code: String,

    /// La ciudad.
    #[arg(long, value_name = "CIUDAD")]
    city: String,

    /// La provincia o la región.
    #[arg(long, value_name = "PROVINCIA")]
    state: Option<String>,

    /// El país, con su código de dos letras (ES, PT, FR…).
    #[arg(long, value_name = "PAÍS", value_parser = country_code)]
    country: String,

    /// El tipo de id fiscal, como lo nombra Stripe (`es_cif` para un NIF
    /// español, `eu_vat` para un VAT de la UE).
    #[arg(long, value_name = "TIPO", requires = "tax_id")]
    tax_id_type: Option<String>,

    /// El id fiscal, como B12345678.
    #[arg(long, value_name = "ID", requires = "tax_id_type")]
    tax_id: Option<String>,

    /// Facturas ya emitidas que pasan a estos datos, por el id que da
    /// `fundaia billing invoices`. Varias, separadas por espacios.
    #[arg(long = "replace", value_name = "DOCUMENTO", num_args = 1..)]
    replace: Vec<String>,

    /// Sustituye las facturas sin preguntar.
    #[arg(long)]
    yes: bool,

    #[command(flatten)]
    workspace: WorkspaceChoice,
}

#[derive(Debug, PartialEq, Eq)]
enum Consent {
    NotNeeded,
    Given,
    Ask,
    Missing,
}

pub async fn run(client: &ApiClient, args: DetailsArgs, format: Format) -> Result<()> {
    match args.command {
        None => show(client, args.workspace.workspace.as_deref(), format).await,
        Some(DetailsCommand::Set(args)) => set(client, *args, format).await,
        Some(DetailsCommand::Link(args)) => link(client, args, format).await,
    }
}

async fn link(client: &ApiClient, args: LinkArgs, format: Format) -> Result<()> {
    let workspace = client
        .find_workspace(args.workspace.workspace.as_deref())
        .await?;
    let Some(to) = given(args.email.as_deref()) else {
        let answer = client.billing_details_link(&workspace.id).await?;
        if format.answered_in_json(&answer.raw) {
            return Ok(());
        }
        println!();
        println!("  {}", sanitise::plain(&answer.body.url));
        println!(
            "  {}",
            expiry_words(&answer.body.expires_at).style(theme::muted())
        );
        println!();
        return Ok(());
    };

    if args.preview {
        let answer = client
            .billing_details_link_preview(&workspace.id, &to)
            .await?;
        if format.answered_in_json(&answer.raw) {
            return Ok(());
        }
        print_email(&answer.body.to, &answer.body.subject, &answer.body.text);
        println!("  {}", "No se ha mandado nada.".style(theme::muted()));
        println!();
        return Ok(());
    }

    let interactive = !format.is_json() && std::io::stdin().is_terminal();
    match consent_for(1, args.yes, interactive) {
        Consent::NotNeeded | Consent::Given => {}
        Consent::Missing => return Err(Refused::invalid(missing_send_consent_words(&to)).into()),
        Consent::Ask => {
            if !asked(&send_question_words(&to))? {
                println!("  {}", "Sin enviar.".style(theme::muted()));
                return Ok(());
            }
        }
    }

    let answer = client.send_billing_details_link(&workspace.id, &to).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!();
    println!(
        "  {} Enlace mandado a {}.",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&answer.body.to).style(theme::strong())
    );
    println!(
        "  {}",
        expiry_words(&answer.body.expires_at).style(theme::muted())
    );
    println!();
    Ok(())
}

fn print_email(to: &str, subject: &str, text: &str) {
    println!();
    println!(
        "  {} {}",
        "para  ".style(theme::muted()),
        sanitise::plain(to)
    );
    println!(
        "  {} {}",
        "asunto".style(theme::muted()),
        sanitise::plain(subject)
    );
    println!();
    for line in text.lines() {
        println!("  {}", sanitise::plain(line));
    }
    println!();
}

fn expiry_words(expires_at: &str) -> String {
    format!(
        "Sirve hasta el {}.",
        sanitise::plain(expires_at.get(..10).unwrap_or(expires_at))
    )
}

fn send_question_words(to: &str) -> String {
    format!(
        "Vas a mandar a {} el enlace para rellenar los datos de facturación.",
        sanitise::plain(to)
    )
}

fn missing_send_consent_words(to: &str) -> String {
    format!(
        "mandar el enlace a {} sale de Fundaia, así que repite con --yes para confirmarlo, o mira antes el correo con --preview",
        sanitise::plain(to)
    )
}

async fn show(client: &ApiClient, reference: Option<&str>, format: Format) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    let answer = client.billing_details(&workspace.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!();
    println!(
        "  {}",
        sanitise::plain(&workspace.name).style(theme::strong())
    );
    match &answer.body.details {
        Some(details) => {
            for (label, value) in detail_lines(details) {
                println!("  {} {value}", label.style(theme::muted()));
            }
        }
        None => println!(
            "  {}",
            "Sin datos de facturación. Ponlos con `fundaia billing details set`."
                .style(theme::muted())
        ),
    }
    println!();
    Ok(())
}

async fn set(client: &ApiClient, args: SetDetailsArgs, format: Format) -> Result<()> {
    let workspace = client
        .find_workspace(args.workspace.workspace.as_deref())
        .await?;
    let change = change_of(&args);
    let replacing = change.replace_document_ids.len();
    let interactive = !format.is_json() && std::io::stdin().is_terminal();

    match consent_for(replacing, args.yes, interactive) {
        Consent::NotNeeded | Consent::Given => {}
        Consent::Missing => return Err(Refused::invalid(missing_consent_words(replacing)).into()),
        Consent::Ask => {
            if !asked(&question_words(&change.replace_document_ids))? {
                println!("  {}", "Sin cambios.".style(theme::muted()));
                return Ok(());
            }
        }
    }

    let answer = client
        .change_billing_details(&workspace.id, &change)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    if let Some(pending) = &answer.body.pending {
        println!();
        println!(
            "  {} {}",
            "…".style(theme::warning()),
            sanitise::plain(&pending.message)
        );
        println!();
        return Ok(());
    }

    println!();
    println!(
        "  {} Datos de facturación de {} guardados.",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&workspace.name).style(theme::strong())
    );
    if answer.body.replacements.is_empty() {
        println!(
            "  {}",
            "Las próximas facturas salen con estos datos.".style(theme::muted())
        );
    } else {
        println!();
        replacement_table(&answer.body.replacements).print();
    }
    println!();
    Ok(())
}

fn change_of(args: &SetDetailsArgs) -> BillingDetailsChange {
    let tax_id = match (
        given(args.tax_id_type.as_deref()),
        given(args.tax_id.as_deref()),
    ) {
        (Some(kind), Some(value)) => Some(TaxId {
            kind: kind.to_lowercase(),
            value,
        }),
        _ => None,
    };
    BillingDetailsChange {
        details: BillingDetails {
            name: args.name.trim().to_owned(),
            email: given(Some(&args.email)),
            line1: given(Some(&args.line1)),
            line2: given(args.line2.as_deref()),
            postal_code: given(Some(&args.postal_code)),
            city: given(Some(&args.city)),
            state: given(args.state.as_deref()),
            country: Some(args.country.clone()),
            tax_id,
        },
        replace_document_ids: args
            .replace
            .iter()
            .filter_map(|id| given(Some(id)))
            .collect(),
    }
}

fn given(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToOwned::to_owned)
}

fn country_code(typed: &str) -> Result<String, String> {
    let code = typed.trim();
    if code.len() == 2 && code.chars().all(|letter| letter.is_ascii_alphabetic()) {
        Ok(code.to_ascii_uppercase())
    } else {
        Err(format!(
            "`{typed}` no es un código de país. Escribe sus dos letras, como ES"
        ))
    }
}

fn consent_for(replacing: usize, yes: bool, interactive: bool) -> Consent {
    match (replacing, yes, interactive) {
        (0, _, _) => Consent::NotNeeded,
        (_, true, _) => Consent::Given,
        (_, false, true) => Consent::Ask,
        (_, false, false) => Consent::Missing,
    }
}

fn missing_consent_words(replacing: usize) -> String {
    format!(
        "sustituir {} emite rectificativas, así que repite con --yes para confirmarlo",
        invoices_words(replacing)
    )
}

fn question_words(documents: &[String]) -> String {
    let listed: Vec<String> = documents.iter().map(|id| sanitise::plain(id)).collect();
    format!(
        "Vas a sustituir {} ({}). Cada una recibe una rectificativa y otra nueva con estos datos (si corresponde menos IVA, se devuelve la diferencia).",
        invoices_words(documents.len()),
        listed.join(", ")
    )
}

fn asked(question: &str) -> Result<bool> {
    eprint!(
        "\n  {} {question}\n  ¿Seguir? [s/N] ",
        "¿".style(theme::warning())
    );
    std::io::stderr()
        .flush()
        .context("no se pudo escribir la pregunta")?;
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .context("no se pudo leer la respuesta")?;
    Ok(is_yes(&line))
}

fn detail_lines(details: &BillingDetails) -> Vec<(&'static str, String)> {
    let mut lines = vec![("nombre   ", sanitise::plain(&details.name))];
    if let Some(email) = &details.email {
        lines.push(("correo   ", sanitise::plain(email)));
    }
    let address = address_words(details);
    if !address.is_empty() {
        lines.push(("dirección", address));
    }
    if let Some(country) = &details.country {
        lines.push(("país     ", sanitise::plain(country)));
    }
    if let Some(tax_id) = &details.tax_id {
        lines.push((
            "id fiscal",
            format!(
                "{} ({})",
                sanitise::plain(&tax_id.value),
                sanitise::plain(&tax_id.kind)
            ),
        ));
    }
    lines
}

fn address_words(details: &BillingDetails) -> String {
    let town = [details.postal_code.as_deref(), details.city.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    [
        details.line1.clone(),
        details.line2.clone(),
        Some(town).filter(|town| !town.is_empty()),
        details.state.clone(),
    ]
    .into_iter()
    .flatten()
    .map(|part| sanitise::plain(&part))
    .collect::<Vec<_>>()
    .join(", ")
}

fn refunded_words(refunded_micros: i64) -> String {
    if refunded_micros > 0 {
        amount_words(refunded_micros, "eur")
    } else {
        String::new()
    }
}

fn replacement_table(replacements: &[Replacement]) -> Table {
    let mut table = Table::new(&["sustituida", "rectificativa", "nueva", "IVA devuelto"]);
    for replacement in replacements {
        table.push(vec![
            Cell::styled(sanitise::plain(&replacement.original_id), theme::muted()),
            Cell::styled(
                sanitise::plain(&replacement.credit_note_number),
                theme::warning(),
            ),
            Cell::styled(
                sanitise::plain(&replacement.replacement_number),
                theme::strong(),
            ),
            Cell::plain(refunded_words(replacement.refunded_micros)),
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
        args: DetailsArgs,
    }

    fn parsed(arguments: &[&str]) -> Result<DetailsArgs, clap::Error> {
        Harness::try_parse_from(std::iter::once("details").chain(arguments.iter().copied()))
            .map(|harness| harness.args)
    }

    fn set_with(arguments: &[&str]) -> Result<SetDetailsArgs, clap::Error> {
        let mut all = vec![
            "set",
            "--name",
            "Clínica Norte, S.L.",
            "--email",
            "facturas@clinica.example.test",
            "--line1",
            "Calle Mayor 1",
            "--postal-code",
            "28001",
            "--city",
            "Madrid",
            "--country",
            "es",
        ];
        all.extend_from_slice(arguments);
        parsed(&all).and_then(|args| match args.command {
            Some(DetailsCommand::Set(set)) => Ok(*set),
            _ => Err(clap::Error::new(clap::error::ErrorKind::MissingSubcommand)),
        })
    }

    fn body_of(arguments: &[&str]) -> serde_json::Value {
        set_with(arguments)
            .map(|args| serde_json::to_value(change_of(&args)).unwrap_or_default())
            .unwrap_or_default()
    }

    const DETAILS: &str = r#"{ "details": {
        "name": "Clínica Norte, S.L.", "email": "facturas@clinica.example.test",
        "line1": "Calle Mayor 1", "line2": "2º B", "postalCode": "28001", "city": "Madrid",
        "state": "Madrid", "country": "ES", "taxId": { "type": "es_cif", "value": "B12345678" }
    } }"#;

    const CHANGED: &str = r#"{ "details": {
        "name": "Clínica Norte, S.L.", "email": "facturas@clinica.example.test",
        "line1": "Calle Mayor 1", "line2": null, "postalCode": "28001", "city": "Madrid",
        "state": null, "country": "ES", "taxId": null },
        "replacements": [ { "originalId": "fdc_1", "creditNoteNumber": "FA-2026-0004",
                            "replacementNumber": "FA-2026-0005" } ] }"#;

    fn details() -> BillingDetails {
        serde_json::from_str::<crate::api::models::invoicing::BillingDetailsAnswer>(DETAILS)
            .expect("the details the server sends parse")
            .details
            .unwrap_or_default()
    }

    fn line(label: &str) -> String {
        detail_lines(&details())
            .into_iter()
            .find(|(name, _)| name.trim() == label)
            .map(|(_, value)| value)
            .unwrap_or_default()
    }

    #[test]
    fn it_should_show_the_details_without_a_subcommand() {
        assert!(parsed(&[]).is_ok_and(|args| args.command.is_none()));
    }

    #[test]
    fn it_should_read_the_workspace_whose_details_to_show() {
        assert_eq!(
            parsed(&["--workspace", "clinica-norte"])
                .ok()
                .and_then(|args| args.workspace.workspace),
            Some("clinica-norte".to_owned())
        );
    }

    #[test]
    fn it_should_refuse_details_without_a_country() {
        assert!(parsed(&[
            "set",
            "--name",
            "Clínica",
            "--email",
            "a@clinica.example.test",
            "--line1",
            "Calle Mayor 1",
            "--postal-code",
            "28001",
            "--city",
            "Madrid",
        ])
        .is_err());
    }

    #[test]
    fn it_should_refuse_a_country_that_is_not_two_letters() {
        assert!(set_with(&["--country", "España"]).is_err());
    }

    #[test]
    fn it_should_send_the_country_in_capitals() {
        assert_eq!(body_of(&[])["country"], "ES");
    }

    #[test]
    fn it_should_refuse_a_tax_id_without_its_type() {
        assert!(set_with(&["--tax-id", "B12345678"]).is_err());
    }

    #[test]
    fn it_should_send_the_tax_id_with_its_type() {
        assert_eq!(
            body_of(&["--tax-id-type", "ES_CIF", "--tax-id", "B12345678"])["taxId"],
            serde_json::json!({ "type": "es_cif", "value": "B12345678" })
        );
    }

    #[test]
    fn it_should_send_no_tax_id_when_none_was_given() {
        assert_eq!(body_of(&[])["taxId"], serde_json::Value::Null);
    }

    #[test]
    fn it_should_send_every_field_so_the_details_are_replaced_whole() {
        assert_eq!(body_of(&[])["line2"], serde_json::Value::Null);
    }

    #[test]
    fn it_should_send_the_postal_code_in_camel_case() {
        assert_eq!(body_of(&[])["postalCode"], "28001");
    }

    #[test]
    fn it_should_send_the_documents_to_replace() {
        assert_eq!(
            body_of(&["--replace", "fdc_1", "fdc_2"])["replaceDocumentIds"],
            serde_json::json!(["fdc_1", "fdc_2"])
        );
    }

    #[test]
    fn it_should_read_the_documents_to_replace_from_repeated_flags() {
        assert_eq!(
            body_of(&["--replace", "fdc_1", "--replace", "fdc_2"])["replaceDocumentIds"],
            serde_json::json!(["fdc_1", "fdc_2"])
        );
    }

    #[test]
    fn it_should_leave_out_the_documents_to_replace_when_there_are_none() {
        assert!(body_of(&[]).get("replaceDocumentIds").is_none());
    }

    #[test]
    fn it_should_not_ask_when_nothing_is_replaced() {
        assert_eq!(consent_for(0, false, false), Consent::NotNeeded);
    }

    #[test]
    fn it_should_take_yes_as_the_consent_to_replace() {
        assert_eq!(consent_for(2, true, false), Consent::Given);
    }

    #[test]
    fn it_should_ask_at_a_terminal_before_replacing() {
        assert_eq!(consent_for(2, false, true), Consent::Ask);
    }

    #[test]
    fn it_should_refuse_to_replace_without_a_terminal_or_yes() {
        assert_eq!(consent_for(1, false, false), Consent::Missing);
    }

    #[test]
    fn it_should_say_yes_is_what_replacing_without_a_terminal_needs() {
        assert!(missing_consent_words(2).contains("--yes"));
    }

    #[test]
    fn it_should_name_the_invoices_it_is_about_to_replace() {
        assert!(question_words(&["fdc_1".to_owned(), "fdc_2".to_owned()])
            .starts_with("Vas a sustituir 2 facturas (fdc_1, fdc_2)"));
    }

    #[test]
    fn it_should_write_the_address_on_one_line() {
        assert_eq!(
            line("dirección"),
            "Calle Mayor 1, 2º B, 28001 Madrid, Madrid"
        );
    }

    #[test]
    fn it_should_show_the_tax_id_with_its_type() {
        assert_eq!(line("id fiscal"), "B12345678 (es_cif)");
    }

    #[test]
    fn it_should_show_each_replacement_with_its_corrective_and_new_number() {
        let changed: crate::api::models::invoicing::BillingDetailsChanged =
            serde_json::from_str(CHANGED).expect("the change the server answers parses");
        let row = theme::silenced(|| replacement_table(&changed.replacements).rendered())
            .lines()
            .find(|line| line.contains("fdc_1"))
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(row, "fdc_1 FA-2026-0004 FA-2026-0005");
    }

    #[test]
    fn it_should_write_the_vat_refunded_by_a_replacement() {
        assert_eq!(refunded_words(5_210_000), "5,21 €");
    }

    #[test]
    fn it_should_write_nothing_when_nothing_was_refunded() {
        assert_eq!(refunded_words(0), "");
    }

    fn link_with(arguments: &[&str]) -> Result<LinkArgs, clap::Error> {
        let mut all = vec!["link"];
        all.extend_from_slice(arguments);
        parsed(&all).and_then(|args| match args.command {
            Some(DetailsCommand::Link(link)) => Ok(link),
            _ => Err(clap::Error::new(clap::error::ErrorKind::MissingSubcommand)),
        })
    }

    #[test]
    fn it_should_generate_the_link_without_an_address() {
        assert!(link_with(&[]).is_ok_and(|args| args.email.is_none()));
    }

    #[test]
    fn it_should_read_the_address_to_send_the_link_to() {
        assert_eq!(
            link_with(&["--email", "ana@empresa.example"])
                .ok()
                .and_then(|args| args.email),
            Some("ana@empresa.example".to_owned())
        );
    }

    #[test]
    fn it_should_refuse_a_preview_without_an_address() {
        assert!(link_with(&["--preview"]).is_err());
    }

    #[test]
    fn it_should_read_the_workspace_of_the_link() {
        assert_eq!(
            link_with(&["--workspace", "reservpark"])
                .ok()
                .and_then(|args| args.workspace.workspace),
            Some("reservpark".to_owned())
        );
    }

    #[test]
    fn it_should_say_yes_or_preview_is_what_sending_without_a_terminal_needs() {
        assert!(missing_send_consent_words("ana@empresa.example").contains("--yes"));
    }

    #[test]
    fn it_should_say_until_when_the_link_works() {
        assert_eq!(
            expiry_words("2026-12-17T10:00:00.000Z"),
            "Sirve hasta el 2026-12-17."
        );
    }

    #[test]
    fn it_should_read_the_vies_wait_from_a_save() {
        let changed: crate::api::models::invoicing::BillingDetailsChanged = serde_json::from_str(
            r#"{ "details": null, "replacements": [],
                 "pending": { "emailedTo": "ana@empresa.example", "message": "Estamos comprobando tu NIF-IVA en VIES." } }"#,
        )
        .unwrap_or_default();
        assert_eq!(
            changed.pending.map(|pending| pending.message),
            Some("Estamos comprobando tu NIF-IVA en VIES.".to_owned())
        );
    }
}
