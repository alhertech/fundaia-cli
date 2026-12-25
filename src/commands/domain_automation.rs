use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::dns::{DnsAutomation, DomainAutomation};
use crate::api::models::Domain;
use crate::commands::dns::provider_name;
use crate::commands::domains::print_domain_steps;
use crate::output::Format;
use crate::render::{sanitise, theme};

const CERTIFICATE_WAIT: &str =
    "Mientras se emite el certificado, que suele tardar unos minutos, quien entre verá un error de certificado en vez de tu servicio.";

pub async fn automate(
    client: &ApiClient,
    domain_id: &str,
    replace: bool,
    format: Format,
) -> Result<()> {
    let answer = client.automate_domain_dns(domain_id, replace).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    for line in outcome_lines(&answer.body.automation, &answer.body.domain, replace) {
        println!("{line}");
    }
    if answer.body.domain.state != "active" {
        print_domain_steps(&answer.body.domain);
    }
    Ok(())
}

pub fn records_line(automation: &DomainAutomation) -> String {
    format!(
        "Registros creados en {} ({})",
        provider_name(&automation.provider),
        sanitise::plain(&automation.zone)
    )
}

pub fn outcome_lines(automation: &DnsAutomation, domain: &Domain, replaced: bool) -> Vec<String> {
    let mut lines = vec![
        String::new(),
        format!(
            "  {} {}",
            "Registros en Cloudflare".style(theme::strong()),
            format!("({})", sanitise::plain(&automation.zone)).style(theme::muted())
        ),
    ];

    for record in &automation.created {
        lines.push(record_line(
            theme::CHECK.style(theme::success()).to_string(),
            &record.kind,
            &sanitise::plain(&record.name),
            "creado".style(theme::success()).to_string(),
        ));
    }
    for record in &automation.skipped {
        let why = record
            .reason
            .as_deref()
            .map(|reason| format!("sin cambios. {}", sanitise::plain(reason)))
            .unwrap_or_else(|| "sin cambios".to_owned());
        lines.push(record_line(
            theme::SKIP.style(theme::muted()).to_string(),
            &record.kind,
            &sanitise::plain(&record.name),
            why.style(theme::muted()).to_string(),
        ));
    }
    for record in &automation.conflicts {
        lines.push(record_line(
            "!".style(theme::warning()).to_string(),
            &record.kind,
            &format!(
                "{} {} {}",
                sanitise::plain(&record.name),
                theme::ARROW,
                sanitise::plain(&record.content)
            ),
            "apunta a otro sitio, no se ha tocado"
                .style(theme::warning())
                .to_string(),
        ));
    }

    if !automation.conflicts.is_empty() {
        lines.extend(conflict_advice(domain));
    } else if replaced {
        lines.push(String::new());
        lines.push(format!("  {}", CERTIFICATE_WAIT.style(theme::muted())));
    }

    lines
}

fn record_line(mark: String, kind: &str, name: &str, outcome: String) -> String {
    format!("    {mark} {:<6} {name}   {outcome}", sanitise::plain(kind))
}

fn conflict_advice(domain: &Domain) -> Vec<String> {
    let host = sanitise::plain(&domain.host);
    vec![
        String::new(),
        format!(
            "  {} {} ya sirve otra cosa, y Fundaia no lo cambia sin que lo pidas.",
            "!".style(theme::warning()),
            host.style(theme::strong())
        ),
        format!(
            "    Para que apunte aquí, usa {}",
            format!(
                "fundaia domains automate {} --replace",
                sanitise::plain(&domain.id)
            )
            .style(theme::accent())
        ),
        format!(
            "    {}",
            format!(
                "Al reemplazarlo, lo que sirve hoy {host} deja de responder en ese nombre. {CERTIFICATE_WAIT}"
            )
            .style(theme::muted())
        ),
    ]
}

pub fn no_connection_lines(domain: &Domain) -> Vec<String> {
    vec![
        format!(
            "  {} Ninguna de tus conexiones de DNS llega a la zona de {}, así que los registros no se han creado.",
            "!".style(theme::warning()),
            sanitise::plain(&domain.host).style(theme::strong())
        ),
        format!(
            "    {}",
            format!(
                "Créalos tú, o conecta la cuenta con `fundaia dns connect cloudflare` y luego `fundaia domains automate {}`.",
                sanitise::plain(&domain.id)
            )
            .style(theme::muted())
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn domain() -> Domain {
        serde_json::from_value(serde_json::json!({
            "id": "dom_1",
            "host": "app.example.test",
            "kind": "custom",
            "state": "pending-dns",
            "url": "https://app.example.test",
        }))
        .expect("a domain")
    }

    fn automation(json: serde_json::Value) -> DnsAutomation {
        serde_json::from_value(json).expect("an automation")
    }

    fn conflicted() -> DnsAutomation {
        automation(serde_json::json!({
            "zone": "example.test",
            "created": [{ "type": "TXT", "name": "_fundaia-verify.app.example.test" }],
            "skipped": [],
            "conflicts": [{ "type": "A", "name": "app.example.test", "content": "203.0.113.7" }],
        }))
    }

    fn clean() -> DnsAutomation {
        automation(serde_json::json!({
            "zone": "example.test",
            "created": [
                { "type": "TXT", "name": "_fundaia-verify.app.example.test" },
                { "type": "CNAME", "name": "app.example.test" }
            ],
            "skipped": [{ "type": "TXT", "name": "_fundaia-verify.app.example.test", "reason": "Ya estaba" }],
            "conflicts": [],
        }))
    }

    fn rendered(automation: &DnsAutomation, replaced: bool) -> String {
        theme::silenced(|| outcome_lines(automation, &domain(), replaced).join("\n"))
    }

    #[test]
    fn it_should_list_each_record_it_created() {
        assert!(rendered(&clean(), false).contains("CNAME  app.example.test   creado"));
    }

    #[test]
    fn it_should_say_why_a_record_was_left_as_it_was() {
        assert!(rendered(&clean(), false).contains("sin cambios. Ya estaba"));
    }

    #[test]
    fn it_should_show_where_a_conflicting_record_points() {
        assert!(rendered(&conflicted(), false).contains("app.example.test → 203.0.113.7"));
    }

    #[test]
    fn it_should_say_how_to_replace_a_conflicting_record() {
        assert!(rendered(&conflicted(), false).contains("fundaia domains automate dom_1 --replace"));
    }

    #[test]
    fn it_should_warn_about_the_certificate_before_replacing() {
        assert!(rendered(&conflicted(), false).contains("Mientras se emite el certificado"));
    }

    #[test]
    fn it_should_warn_about_the_certificate_after_replacing() {
        assert!(rendered(&clean(), true).contains("Mientras se emite el certificado"));
    }

    #[test]
    fn it_should_not_offer_to_replace_when_nothing_conflicts() {
        assert!(!rendered(&clean(), false).contains("--replace"));
    }

    #[test]
    fn it_should_read_the_answer_with_the_domain_beside_the_records() {
        let answered: crate::api::models::dns::AutomatedDomain =
            serde_json::from_value(serde_json::json!({
                "zone": "example.test",
                "created": [],
                "skipped": [],
                "conflicts": [],
                "domain": {
                    "id": "dom_1",
                    "host": "app.example.test",
                    "kind": "custom",
                    "state": "pending-dns",
                    "url": "https://app.example.test",
                    "automation": { "provider": "cloudflare", "zone": "example.test", "records": 2, "connectionId": "dnc_1" },
                },
            }))
            .expect("an automated domain");
        assert_eq!(
            answered
                .domain
                .automation
                .map(|automation| records_line(&automation)),
            Some("Registros creados en Cloudflare (example.test)".to_owned())
        );
    }

    #[test]
    fn it_should_read_an_added_domain_without_automation() {
        let added: crate::api::models::dns::AddedDomain =
            serde_json::from_value(serde_json::json!({
                "domain": {
                    "id": "dom_1",
                    "host": "app.example.test",
                    "kind": "custom",
                    "state": "pending-dns",
                    "url": "https://app.example.test",
                    "automation": null,
                },
                "automation": null,
            }))
            .expect("an added domain");
        assert!(added.automation.is_none());
    }

    #[test]
    fn it_should_say_how_to_automate_later_when_no_connection_reaches_the_zone() {
        assert!(
            theme::silenced(|| no_connection_lines(&domain()).join("\n"))
                .contains("`fundaia domains automate dom_1`")
        );
    }
}
