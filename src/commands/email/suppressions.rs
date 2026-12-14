use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::{OwoColorize, Style};
use serde_json::{Map, Value};

use super::shared::{confirmed, done, removed};
use crate::api::client::{ApiClient, EmailPage};
use crate::commands::team::project_for;
use crate::output::Format;
use crate::render::table::{truncate, Cell, Table};
use crate::render::{sanitise, theme, time};

#[derive(Args)]
pub struct SuppressionsArgs {
    #[command(subcommand)]
    command: Option<SuppressionsCommand>,
}

#[derive(Subcommand)]
enum SuppressionsCommand {
    /// Las direcciones a las que no se envía porque rebotaron, se quejaron, se dieron
    /// de baja o las pusiste tú.
    List {
        /// Parte de la dirección.
        #[arg(long, value_name = "PALABRAS")]
        search: Option<String>,

        /// Cuántas, como mucho.
        #[arg(long, value_name = "N")]
        limit: Option<u32>,
    },

    /// Deja de enviar a una dirección.
    Add {
        #[arg(value_name = "DIRECCIÓN")]
        address: String,

        /// Por qué, para quien lo lea luego.
        #[arg(long, value_name = "MOTIVO")]
        detail: Option<String>,
    },

    /// Vuelve a enviar a una dirección suprimida.
    Remove {
        #[arg(value_name = "DIRECCIÓN")]
        address: String,

        /// La dirección, repetida.
        #[arg(long, value_name = "DIRECCIÓN")]
        confirm: Option<String>,
    },
}

#[derive(Args)]
pub struct RequestsArgs {
    /// Las anteriores a esta (su número), para seguir hacia atrás.
    #[arg(long, value_name = "N")]
    before: Option<u64>,

    /// Cuántas, como mucho.
    #[arg(long, value_name = "N")]
    limit: Option<u32>,
}

fn reason_word(reason: &str) -> &str {
    match reason {
        "bounce" => "rebote",
        "complaint" => "queja",
        "unsubscribe" => "baja",
        "manual" => "a mano",
        other => other,
    }
}

fn suppression_body(address: &str, detail: Option<&str>) -> Value {
    let mut body = Map::new();
    body.insert("address".into(), address.trim().into());
    if let Some(detail) = detail {
        body.insert("detail".into(), detail.into());
    }
    Value::Object(body)
}

fn http_style(status: u16) -> Style {
    match status {
        200..=299 => theme::success(),
        400..=499 => theme::warning(),
        _ => theme::danger(),
    }
}

pub async fn run(
    client: &ApiClient,
    project: Option<&str>,
    args: SuppressionsArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    match args.command {
        None => list(client, project_id, None, None, format).await,
        Some(SuppressionsCommand::List { search, limit }) => {
            list(client, project_id, search.as_deref(), limit, format).await
        }
        Some(SuppressionsCommand::Add { address, detail }) => {
            let answer = client
                .add_email_suppression(project_id, &suppression_body(&address, detail.as_deref()))
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&format!(
                "no se envía más a {}",
                sanitise::plain(&answer.body.suppression.address).style(theme::strong())
            ));
            Ok(())
        }
        Some(SuppressionsCommand::Remove { address, confirm }) => {
            let address = address.trim();
            confirmed(
                confirm.as_deref(),
                &[address],
                format!(
                    "si `{address}` rebotó o se quejó, volver a escribirle daña la reputación del dominio. Repítela con --confirm {address}"
                ),
            )?;
            client.remove_email_suppression(project_id, address).await?;
            removed(
                format,
                address,
                format!("{} puede volver a recibir", sanitise::plain(address)),
            );
            Ok(())
        }
    }
}

async fn list(
    client: &ApiClient,
    project_id: &str,
    search: Option<&str>,
    limit: Option<u32>,
    format: Format,
) -> Result<()> {
    let answer = client
        .email_suppressions(
            project_id,
            &EmailPage {
                search,
                limit,
                ..EmailPage::default()
            },
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let mut table = Table::new(&["dirección", "motivo", "detalle", "desde"]);
    for suppression in &answer.body.suppressions {
        table.push(vec![
            Cell::styled(suppression.address.clone(), theme::strong()),
            Cell::plain(reason_word(&suppression.reason)),
            Cell::styled(truncate(&suppression.detail, 60), theme::muted()),
            Cell::styled(time::when(&suppression.created_at), theme::muted()),
        ]);
    }
    table.print_or("  Ninguna dirección suprimida.");
    Ok(())
}

pub async fn requests(
    client: &ApiClient,
    project: Option<&str>,
    args: &RequestsArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let before = args.before.map(|seq| seq.to_string());
    let answer = client
        .email_requests(
            &project.id,
            &EmailPage {
                before: before.as_deref(),
                limit: args.limit,
                ..EmailPage::default()
            },
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let mut table = Table::new(&["#", "método", "ruta", "estado", "ms", "clave", "cuándo"]);
    for request in &answer.body.requests {
        table.push(vec![
            Cell::styled(request.seq.to_string(), theme::muted()),
            Cell::plain(request.method.clone()),
            Cell::plain(truncate(&request.path, 48)),
            Cell::styled(request.status.to_string(), http_style(request.status)),
            Cell::plain(request.duration_ms.to_string()),
            Cell::styled(
                request.api_key_id.clone().unwrap_or_default(),
                theme::muted(),
            ),
            Cell::styled(time::when(&request.at), theme::muted()),
        ]);
    }
    table.print_or("  Nadie ha llamado todavía a la API de correo de este proyecto.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_add_a_suppression_with_its_reason() {
        assert_eq!(
            suppression_body(" ana@example.org ", Some("Pidió la baja por teléfono")),
            serde_json::json!({ "address": "ana@example.org", "detail": "Pidió la baja por teléfono" })
        );
    }

    #[test]
    fn it_should_name_a_bounce_in_spanish() {
        assert_eq!(reason_word("bounce"), "rebote");
    }
}
