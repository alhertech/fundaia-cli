use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use super::shared::{confirmed, done, hint, removed, status_style, switch_of, yes_no};
use crate::api::client::ApiClient;
use crate::api::models::email::{DnsPublication, EmailDnsRecord, EmailDomain};
use crate::commands::team::project_for;
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

#[derive(Args)]
pub struct DomainsArgs {
    #[command(subcommand)]
    command: Option<DomainsCommand>,
}

#[derive(Subcommand)]
enum DomainsCommand {
    /// Los dominios desde los que envía el proyecto, con su estado.
    List,

    /// Añade un dominio y dice los registros DNS (DKIM, SPF y DMARC) que hay
    /// que publicar para enviar desde él.
    Add {
        /// El dominio, como tienda.com o correo.tienda.com.
        #[arg(value_name = "DOMINIO")]
        name: String,

        /// El subdominio por el que vuelven los rebotes, que es send si no dices otro.
        #[arg(long = "return-path", value_name = "ETIQUETA")]
        return_path: Option<String>,
    },

    /// Un dominio con cada registro DNS, su estado y su valor entero, listo
    /// para copiar.
    Show {
        /// Su nombre o su id.
        #[arg(value_name = "DOMINIO")]
        domain: String,
    },

    /// Comprueba ahora sus registros DNS; la plataforma también lo hace sola
    /// hasta que verifican.
    Verify {
        /// Su nombre o su id.
        #[arg(value_name = "DOMINIO")]
        domain: String,
    },

    /// Publica sus registros en el DNS de la instancia (Cloudflare) cuando la
    /// zona es suya, y dice qué creó y qué tienes que poner tú.
    Dns {
        /// Su nombre o su id.
        #[arg(value_name = "DOMINIO")]
        domain: String,
    },

    /// Cambia el seguimiento de aperturas y clics, el TLS o la recepción.
    Set(DomainSetArgs),

    /// Borra un dominio, así que ya no se puede enviar ni recibir con él.
    Remove {
        /// Su nombre o su id.
        #[arg(value_name = "DOMINIO")]
        domain: String,

        /// El nombre del dominio, repetido.
        #[arg(long, value_name = "DOMINIO")]
        confirm: Option<String>,
    },
}

#[derive(Args)]
struct DomainSetArgs {
    /// Su nombre o su id.
    #[arg(value_name = "DOMINIO")]
    domain: String,

    /// Cuenta quién abre cada correo, con un píxel.
    #[arg(long = "open-tracking", value_parser = ["on", "off"])]
    open_tracking: Option<String>,

    /// Cuenta los clics, pasando cada enlace por la plataforma.
    #[arg(long = "click-tracking", value_parser = ["on", "off"])]
    click_tracking: Option<String>,

    /// opportunistic cifra cuando el otro lado sabe; enforced no entrega si no
    /// puede cifrar.
    #[arg(long, value_parser = ["opportunistic", "enforced"])]
    tls: Option<String>,

    /// Recibe el correo que llega al dominio (pide su registro MX).
    #[arg(long, value_parser = ["on", "off"])]
    receiving: Option<String>,
}

fn domain_change_body(args: &DomainSetArgs) -> Value {
    let mut body = Map::new();
    for (key, value) in [
        ("openTracking", switch_of(args.open_tracking.as_deref())),
        ("clickTracking", switch_of(args.click_tracking.as_deref())),
        ("receiving", switch_of(args.receiving.as_deref())),
    ] {
        if let Some(on) = value {
            body.insert(key.into(), on.into());
        }
    }
    if let Some(tls) = args.tls.as_deref() {
        body.insert("tls".into(), tls.into());
    }
    Value::Object(body)
}

fn domain_status_word(status: &str) -> &str {
    match status {
        "not_started" => "sin comprobar",
        "pending" => "pendiente",
        "verified" => "verificado",
        "failed" => "falló",
        "temporary_failure" => "fallo temporal",
        other => other,
    }
}

fn record_state_word(state: &str) -> &str {
    match state {
        "verified" => "verificado",
        "pending" => "pendiente",
        "mismatch" => "no coincide",
        "temporary_failure" => "fallo temporal",
        other => other,
    }
}

fn purpose_word(purpose: &str) -> &str {
    match purpose {
        "dkim" => "DKIM",
        "spf" => "SPF",
        "dmarc" => "DMARC",
        "return_path_mx" => "MX de rebotes",
        "receiving_mx" => "MX de entrada",
        other => other,
    }
}

fn record_lines(record: &EmailDnsRecord) -> Vec<String> {
    let mut heading = format!(
        "{} {}, {}",
        sanitise::plain(record_state_word(&record.state)).style(status_style(&record.state)),
        sanitise::plain(purpose_word(&record.purpose)).style(theme::strong()),
        sanitise::plain(&record.kind)
    );
    if !record.required {
        heading.push_str(&", opcional".style(theme::muted()).to_string());
    }
    let mut lines = vec![
        heading,
        format!(
            "  {:<9} {}",
            "nombre".style(theme::muted()),
            sanitise::plain(&record.name)
        ),
    ];
    if let Some(priority) = record.priority {
        lines.push(format!(
            "  {:<9} {priority}",
            "prioridad".style(theme::muted())
        ));
    }
    lines.push(format!(
        "  {:<9} {}",
        "valor".style(theme::muted()),
        sanitise::plain(&record.value)
    ));
    if record.state == "mismatch" && !record.found.is_empty() {
        lines.push(format!(
            "  {:<9} {}",
            "hay".style(theme::muted()),
            sanitise::plain(&record.found.join(" | ")).style(theme::warning())
        ));
    }
    lines
}

fn print_domain(domain: &EmailDomain) {
    println!();
    println!(
        "  {}  {}",
        sanitise::plain(&domain.name).style(theme::strong()),
        sanitise::plain(domain_status_word(&domain.status)).style(status_style(&domain.status)),
    );
    let mut facts = vec![
        format!("aperturas {}", yes_no(domain.open_tracking)),
        format!("clics {}", yes_no(domain.click_tracking)),
        format!("TLS {}", sanitise::plain(&domain.tls)),
        format!("recepción {}", yes_no(domain.receiving)),
    ];
    if let Some(checked) = domain.checked_at.as_deref() {
        facts.push(format!("comprobado {}", time::when(checked)));
    }
    println!("  {}", facts.join(", ").style(theme::muted()));
    for record in &domain.records {
        println!();
        for line in record_lines(record) {
            println!("  {line}");
        }
    }
    println!();
    if domain.status != "verified" {
        hint(&format!(
            "Publícalos en tu proveedor de DNS y fundaia email domains verify {} (o domains dns, si la zona está en la instancia).",
            domain.name
        ));
    }
}

fn print_publication(publication: &DnsPublication) {
    if !publication.reachable {
        hint("La instancia no gestiona la zona de este dominio, así que publica los registros a mano.");
        return;
    }
    for record in &publication.created {
        done(&format!(
            "{} {} publicado en {}",
            sanitise::plain(&record.kind),
            sanitise::plain(&record.name),
            sanitise::plain(publication.zone.as_deref().unwrap_or("la zona"))
        ));
    }
    for record in &publication.skipped {
        println!(
            "  {} {} {}: {}",
            "!".style(theme::warning()),
            sanitise::plain(&record.kind),
            sanitise::plain(&record.name),
            sanitise::plain(&record.reason)
        );
    }
}

pub async fn run(
    client: &ApiClient,
    project: Option<&str>,
    args: DomainsArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    match args.command {
        None | Some(DomainsCommand::List) => {
            let answer = client.email_domains(project_id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let mut table = Table::new(&["dominio", "estado", "aperturas", "clics", "recepción"]);
            for domain in &answer.body.domains {
                table.push(vec![
                    Cell::styled(domain.name.clone(), theme::strong()),
                    Cell::styled(
                        domain_status_word(&domain.status),
                        status_style(&domain.status),
                    ),
                    Cell::plain(yes_no(domain.open_tracking)),
                    Cell::plain(yes_no(domain.click_tracking)),
                    Cell::plain(yes_no(domain.receiving)),
                ]);
            }
            table.print_or(
                "  Ningún dominio todavía. Añade uno con fundaia email domains add <dominio>",
            );
            Ok(())
        }
        Some(DomainsCommand::Add { name, return_path }) => {
            let mut fields = Map::new();
            fields.insert("name".into(), name.trim().into());
            if let Some(label) = return_path {
                fields.insert("returnPath".into(), label.trim().into());
            }
            let answer = client
                .add_email_domain(project_id, &Value::Object(fields))
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            print_domain(&answer.body.domain);
            Ok(())
        }
        Some(DomainsCommand::Show { domain }) => {
            let answer = client.email_domain(project_id, domain.trim()).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            print_domain(&answer.body.domain);
            Ok(())
        }
        Some(DomainsCommand::Verify { domain }) => {
            let answer = client
                .verify_email_domain(project_id, domain.trim())
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            print_domain(&answer.body.domain);
            Ok(())
        }
        Some(DomainsCommand::Dns { domain }) => {
            let answer = client.publish_email_dns(project_id, domain.trim()).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            println!();
            print_publication(&answer.body.publication);
            print_domain(&answer.body.domain);
            Ok(())
        }
        Some(DomainsCommand::Set(set)) => {
            let body = domain_change_body(&set);
            if body.as_object().is_none_or(Map::is_empty) {
                return Err(Refused::invalid(
                    "nada que cambiar. Usa --open-tracking, --click-tracking, --tls o --receiving",
                )
                .into());
            }
            let answer = client
                .change_email_domain(project_id, set.domain.trim(), &body)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            print_domain(&answer.body.domain);
            Ok(())
        }
        Some(DomainsCommand::Remove { domain, confirm }) => {
            let found = client
                .email_domain(project_id, domain.trim())
                .await?
                .body
                .domain;
            confirmed(
                confirm.as_deref(),
                &[&found.name, &found.id],
                format!(
                    "borrar `{}` impide enviar y recibir con él hasta añadirlo y verificarlo de nuevo. Repite su nombre con --confirm {}",
                    found.name, found.name
                ),
            )?;
            client.remove_email_domain(project_id, &found.id).await?;
            removed(
                format,
                &found.id,
                format!(
                    "{} ya no es un dominio de correo",
                    sanitise::plain(&found.name)
                ),
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::email::EmailDomainAnswer;

    const DOMAIN: &str = r#"{ "domain": {
        "id": "edm_1", "name": "tienda.com", "status": "pending", "dkimSelector": "fundaia",
        "returnPath": "send", "openTracking": false, "clickTracking": false, "tls": "opportunistic",
        "receiving": false, "createdAt": "2026-10-20T10:00:00.000Z", "verifiedAt": null,
        "checkedAt": null, "nextCheckAt": null, "automated": false,
        "records": [
            { "purpose": "dkim", "type": "TXT", "name": "fundaia._domainkey.tienda.com",
              "value": "v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAxyz0123456789abcdefghijklmnopqrstuvwxyz",
              "priority": null, "required": true, "state": "mismatch", "found": ["v=DKIM1; p=old"] },
            { "purpose": "return_path_mx", "type": "MX", "name": "send.tienda.com",
              "value": "feedback.fundaia.com", "priority": 10, "required": false, "state": "pending", "found": [] }
        ]
    } }"#;

    fn domain() -> EmailDomain {
        serde_json::from_str::<EmailDomainAnswer>(DOMAIN)
            .expect("the domain the server sends parses")
            .domain
    }

    #[test]
    fn it_should_print_a_record_s_value_whole() {
        let record = &domain().records[0];
        let lines = theme::silenced(|| record_lines(record));
        assert!(lines.iter().any(|line| line.ends_with(&record.value)));
    }

    #[test]
    fn it_should_say_what_the_dns_holds_when_it_does_not_match() {
        let lines = theme::silenced(|| record_lines(&domain().records[0]));
        assert_eq!(lines.last().unwrap(), "  hay       v=DKIM1; p=old");
    }

    #[test]
    fn it_should_give_an_mx_record_its_priority() {
        let lines = theme::silenced(|| record_lines(&domain().records[1]));
        assert_eq!(lines[2], "  prioridad 10");
    }

    #[test]
    fn it_should_mark_an_optional_record() {
        let lines = theme::silenced(|| record_lines(&domain().records[1]));
        assert_eq!(lines[0], "pendiente MX de rebotes, MX, opcional");
    }

    #[test]
    fn it_should_send_only_the_domain_settings_asked_for() {
        let args = DomainSetArgs {
            domain: "tienda.com".to_owned(),
            open_tracking: Some("on".to_owned()),
            click_tracking: None,
            tls: Some("enforced".to_owned()),
            receiving: Some("off".to_owned()),
        };
        assert_eq!(
            domain_change_body(&args),
            serde_json::json!({ "openTracking": true, "receiving": false, "tls": "enforced" })
        );
    }
}
