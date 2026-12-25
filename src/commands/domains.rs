use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{Domain, DomainStep};
use crate::commands::{dns, domain_automation};
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::theme;

#[derive(Subcommand)]
pub enum DomainCommand {
    List {
        project: String,
        service: String,
    },

    /// Add one. With no host, generates one under the platform's domain.
    Add(DomainAddArgs),

    /// Check a custom domain's DNS record and certificate now.
    Verify {
        domain_id: String,
    },

    /// Crea en Cloudflare los registros de un dominio propio ya añadido, es decir,
    /// el TXT que prueba que es tuyo y el CNAME que lo trae a Fundaia.
    ///
    /// Usa tu conexión que llegue a la zona (`fundaia dns connections`). Lo que
    /// ya está igual se deja. Si el nombre ya apunta a otro sitio, no lo toca
    /// y lo enseña como conflicto; `--replace` lo cambia. Repetirlo no duplica
    /// nada.
    Automate {
        /// El dominio (dom_…), como lo da `fundaia domains list`.
        domain_id: String,

        /// Borra los registros que hoy ocupan ese nombre y crea el CNAME. Lo
        /// que sirve hoy deja de responder en él, y mientras se emite el
        /// certificado (suele tardar unos minutos) quien entre verá un error
        /// de certificado.
        #[arg(long)]
        replace: bool,
    },

    Remove {
        domain_id: String,
    },
}

#[derive(Args)]
pub struct DomainAddArgs {
    pub project: String,

    pub service: String,

    pub host: Option<String>,

    /// Si el dominio está en una zona de Cloudflare a la que llega una de tus
    /// conexiones, crea los registros por ti (sin reemplazar ninguno que ya
    /// apunte a otro sitio). Sin conexión, el dominio se añade igual y dice
    /// qué registros crear.
    #[arg(long, requires = "host")]
    pub auto: bool,
}

pub async fn run(client: &ApiClient, command: DomainCommand, format: Format) -> Result<()> {
    match command {
        DomainCommand::List { project, service } => {
            domains(client, &project, &service, format).await
        }
        DomainCommand::Add(DomainAddArgs {
            project,
            service,
            host,
            auto,
        }) => add_domain(client, &project, &service, host.as_deref(), auto, format).await,
        DomainCommand::Verify { domain_id } => verify_domain(client, &domain_id, format).await,
        DomainCommand::Automate { domain_id, replace } => {
            domain_automation::automate(client, &domain_id, replace, format).await
        }
        DomainCommand::Remove { domain_id } => remove_domain(client, &domain_id, format).await,
    }
}

pub async fn domains(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let domains = client.domains(&found.id).await?;

    if format.answered_in_json(&domains) {
        return Ok(());
    }

    let mut table = Table::new(&["host", "tipo", "estado", "id"]);

    for domain in &domains {
        let (state, style) = if domain.enabled {
            (
                domain.state.clone(),
                match domain.state.as_str() {
                    "active" => theme::success(),
                    "failed" => theme::danger(),
                    _ => theme::warning(),
                },
            )
        } else {
            ("desactivado".to_string(), theme::muted())
        };

        table.push(vec![
            Cell::styled(
                domain.host.clone(),
                if domain.enabled {
                    theme::strong()
                } else {
                    theme::muted()
                },
            ),
            Cell::styled(domain.kind.clone(), theme::muted()),
            Cell::styled(state, style),
            Cell::styled(domain.id.clone(), theme::muted()),
        ]);
    }

    if table.is_empty() {
        println!("`{}` no responde en ningún host.", found.name);
        return Ok(());
    }

    table.print();

    for domain in &domains {
        if domain.enabled && domain.state != "active" {
            print_domain_progress(domain);
        }
    }

    if domains.iter().all(|domain| !domain.enabled) {
        println!();
        println!(
            "  {}",
            "El servicio es privado. Sus dominios vuelven con `fundaia expose`."
                .style(theme::muted()),
        );
    }

    Ok(())
}

pub async fn verify_domain(client: &ApiClient, domain_id: &str, format: Format) -> Result<()> {
    let domain = client.verify_domain(domain_id).await?;

    if format.answered_in_json(&domain) {
        return Ok(());
    }

    if domain.steps.is_none() {
        println!(
            "{} no es un dominio personalizado, así que no hay nada que comprobar.",
            domain.host.style(theme::strong()),
        );
        return Ok(());
    }

    print_domain_progress(&domain);

    if domain.state == "active" {
        println!();
        println!(
            "  {} {}",
            "✓".style(theme::success()),
            domain.url.clone().style(theme::accent())
        );
    }

    Ok(())
}

pub(crate) fn print_domain_progress(domain: &Domain) {
    let Some(steps) = print_domain_steps(domain) else {
        return;
    };

    if let Some(automation) = domain.automation.as_ref() {
        println!();
        println!(
            "    {}  {}",
            "→".style(theme::muted()),
            domain_automation::records_line(automation).style(theme::accent())
        );
        return;
    }

    let waiting_on_dns = steps.first().is_some_and(|step| step.state != "done");
    if let (true, Some(target)) = (waiting_on_dns, domain.cname_target.as_ref()) {
        println!();
        println!(
            "    {}  CNAME   {}   {}",
            "→".style(theme::muted()),
            domain.dns_label.clone().unwrap_or_else(|| "@".to_string()),
            target.clone().style(theme::accent()),
        );
    }
    if let Some(record) = ownership_record_line(domain) {
        println!(
            "    {}  {}",
            "→".style(theme::muted()),
            record.style(theme::accent())
        );
    }
}

pub(crate) fn print_domain_steps(domain: &Domain) -> Option<&[DomainStep]> {
    let steps = domain.steps.as_deref()?;

    println!();
    println!("  {}", domain.host.style(theme::strong()));

    for step in steps {
        let (mark, style) = match step.state.as_str() {
            "done" => ("✓", theme::success()),
            "working" => ("…", theme::accent()),
            "blocked" => ("✗", theme::danger()),
            _ => (theme::PENDING, theme::muted()),
        };

        println!(
            "    {} {}",
            mark.style(style),
            step.detail.clone().style(if step.state == "done" {
                theme::muted()
            } else {
                theme::strong()
            }),
        );
    }

    Some(steps)
}

pub(crate) fn ownership_record_line(domain: &Domain) -> Option<String> {
    let ownership = domain.ownership.as_ref()?;
    if ownership.verified {
        return None;
    }
    Some(format!("TXT     {}   {}", ownership.name, ownership.value))
}

pub async fn add_domain(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    host: Option<&str>,
    automate: bool,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    let answer = client.add_domain(&service.id, host, automate).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let domain = &answer.body.domain;
    println!(
        "  {} {}",
        theme::CHECK.style(theme::success()),
        domain.url.style(theme::accent())
    );

    match (automate, answer.body.automation.as_ref()) {
        (true, Some(automation)) => {
            for line in domain_automation::outcome_lines(automation, domain, false) {
                println!("{line}");
            }
            if domain.state != "active" {
                print_domain_steps(domain);
            }
        }
        (true, None) => {
            for line in domain_automation::no_connection_lines(domain) {
                println!("{line}");
            }
            print_dns_instructions(domain);
        }
        (false, _) => print_dns_instructions(domain),
    }

    Ok(())
}

fn print_dns_instructions(domain: &Domain) {
    if let Some(instructions) = &domain.dns_instructions {
        println!("  {} {}", "!".style(theme::warning()), instructions);
    }
}

pub async fn remove_domain(client: &ApiClient, domain_id: &str, format: Format) -> Result<()> {
    let deletion = client.remove_domain(domain_id).await?;

    if format.answered_in_json(&serde_json::json!({ "removed": domain_id, "dns": deletion.dns })) {
        return Ok(());
    }

    println!(
        "  {} Dominio eliminado",
        theme::CHECK.style(theme::success())
    );
    dns::print_cleanup(&deletion.dns);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom_domain(verified: bool) -> Domain {
        serde_json::from_value(serde_json::json!({
            "id": "dom_1",
            "host": "app.midominio.com",
            "kind": "custom",
            "state": "pending-dns",
            "url": "https://app.midominio.com",
            "ownership": { "name": "_fundaia-verify.app.midominio.com", "value": "fdv_token", "verified": verified },
        }))
        .expect("a domain")
    }

    #[test]
    fn it_should_show_the_txt_record_that_proves_a_custom_domain() {
        assert_eq!(
            ownership_record_line(&custom_domain(false)).as_deref(),
            Some("TXT     _fundaia-verify.app.midominio.com   fdv_token")
        );
    }

    #[test]
    fn it_should_not_ask_for_the_txt_record_once_the_domain_is_proved() {
        assert_eq!(ownership_record_line(&custom_domain(true)), None);
    }
}
