use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;
use serde_json::Map;

use super::shared::{addresses, attachment_named, hint, print_body, save_file};
use crate::api::client::{ApiClient, EmailPage};
use crate::api::models::email::ReceivedEmail;
use crate::commands::team::project_for;
use crate::commands::upload::human_size;
use crate::output::Format;
use crate::render::table::{truncate, Cell, Table};
use crate::render::{sanitise, theme, time};

#[derive(Args)]
pub struct ReceivedArgs {
    #[command(subcommand)]
    command: Option<ReceivedCommand>,
}

#[derive(Subcommand)]
enum ReceivedCommand {
    /// El correo que ha llegado a los dominios con recepción, lo último primero.
    List {
        /// Los anteriores a este (su id), para seguir hacia atrás.
        #[arg(long, value_name = "CORREO")]
        before: Option<String>,

        /// Cuántos, como mucho.
        #[arg(long, value_name = "N")]
        limit: Option<u32>,
    },

    /// Un correo recibido, con su remitente, destinatarios, adjuntos y texto.
    Show {
        /// Su id.
        #[arg(value_name = "CORREO")]
        received: String,

        /// Imprime solo su HTML.
        #[arg(long)]
        html: bool,
    },

    /// El mensaje tal cual llegó (.eml), en la salida estándar o en un archivo.
    Raw {
        /// Su id.
        #[arg(value_name = "CORREO")]
        received: String,

        /// Dónde guardarlo, en vez de la salida estándar.
        #[arg(long, short, value_name = "ARCHIVO")]
        output: Option<PathBuf>,
    },

    /// Descarga un adjunto de un correo recibido, en la salida estándar o en
    /// un archivo.
    Attachment {
        /// El correo recibido, por su id.
        #[arg(value_name = "CORREO")]
        received: String,

        /// El adjunto, por su nombre o su posición (0, 1…).
        #[arg(value_name = "ADJUNTO")]
        attachment: String,

        /// Dónde guardarlo, en vez de la salida estándar.
        #[arg(long, short, value_name = "ARCHIVO")]
        output: Option<PathBuf>,
    },
}

fn print_received(email: &ReceivedEmail) {
    println!();
    println!(
        "  {}",
        sanitise::plain(&email.subject).style(theme::strong())
    );
    println!("  {}", email.id.style(theme::muted()));
    println!();
    for (label, value) in [
        ("de", sanitise::plain(&email.from)),
        ("sobre", sanitise::plain(&email.envelope_from)),
        ("para", addresses(&email.to)),
        ("cc", addresses(&email.cc)),
        ("responder", addresses(&email.reply_to)),
        ("llegó", time::when(&email.created_at)),
        ("tamaño", human_size(email.size_bytes)),
    ] {
        if !value.is_empty() {
            println!("  {:<10} {value}", label.style(theme::muted()));
        }
    }
    for attachment in &email.attachments {
        println!(
            "  {:<10} {} ({}, {})",
            "adjunto".style(theme::muted()),
            sanitise::plain(&attachment.filename),
            sanitise::plain(&attachment.content_type),
            human_size(attachment.size_bytes)
        );
    }
    println!();
    if email.purged {
        hint("El contenido ya no se guarda porque pasó el tiempo que lo conserva tu plan.");
    } else if let Some(text) = email.text.as_deref().filter(|text| !text.trim().is_empty()) {
        print_body(text);
    } else if email.html.is_some() {
        hint(&format!(
            "Solo tiene HTML. Míralo con fundaia email received show {} --html",
            email.id
        ));
    }
}

pub async fn run(
    client: &ApiClient,
    project: Option<&str>,
    args: ReceivedArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    match args.command {
        None => list(client, project_id, None, None, format).await,
        Some(ReceivedCommand::List { before, limit }) => {
            list(client, project_id, before.as_deref(), limit, format).await
        }
        Some(ReceivedCommand::Show { received, html }) => {
            let answer = client.received_email(project_id, received.trim()).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let email = &answer.body.received;
            if html {
                println!(
                    "{}",
                    sanitise::plain(email.html.as_deref().unwrap_or_default())
                );
                return Ok(());
            }
            print_received(email);
            Ok(())
        }
        Some(ReceivedCommand::Raw {
            received,
            output: into,
        }) => {
            let raw = client
                .received_email_raw(project_id, received.trim())
                .await?;
            let mut described = Map::new();
            described.insert("id".into(), received.trim().into());
            save_file(&raw, into.as_deref(), described, format)
        }
        Some(ReceivedCommand::Attachment {
            received,
            attachment,
            output: into,
        }) => {
            let email = client
                .received_email(project_id, received.trim())
                .await?
                .body
                .received;
            let found = attachment_named(email.attachments, &attachment)?;
            let bytes = client
                .received_attachment(project_id, &email.id, found.position)
                .await?;
            let mut described = Map::new();
            described.insert("id".into(), email.id.into());
            described.insert("attachment".into(), found.filename.into());
            save_file(&bytes, into.as_deref(), described, format)
        }
    }
}

async fn list(
    client: &ApiClient,
    project_id: &str,
    before: Option<&str>,
    limit: Option<u32>,
    format: Format,
) -> Result<()> {
    let answer = client
        .received_emails(
            project_id,
            &EmailPage {
                before,
                limit,
                ..EmailPage::default()
            },
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let mut table = Table::new(&["correo", "de", "para", "asunto", "llegó"]);
    for email in &answer.body.received {
        table.push(vec![
            Cell::styled(email.id.clone(), theme::muted()),
            Cell::plain(truncate(&email.from, 32)),
            Cell::plain(truncate(&email.to.join(", "), 28)),
            Cell::plain(truncate(&email.subject, 48)),
            Cell::styled(time::when(&email.created_at), theme::muted()),
        ]);
    }
    table.print_or(
        "  No ha llegado nada. Activa la recepción con fundaia email domains set <dominio> --receiving on",
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::email::ReceivedEmailAnswer;

    #[test]
    fn it_should_read_a_received_email_with_its_attachments() {
        let answer: ReceivedEmailAnswer = serde_json::from_str(
            r#"{ "received": { "id": "erc_1", "domainId": "edm_1", "envelopeFrom": "ana@example.org",
                "from": "Ana <ana@example.org>", "to": ["soporte@tienda.com"], "cc": [], "replyTo": [],
                "subject": "Ayuda", "sizeBytes": 812, "createdAt": "2026-10-20T10:00:00.000Z", "purged": false,
                "text": "No me llega el pedido", "html": null, "headers": {}, "messageIdHeader": null,
                "attachments": [{ "position": 0, "filename": "foto.png", "contentType": "image/png",
                    "contentId": null, "sizeBytes": 2048 }] } }"#,
        )
        .unwrap();
        assert_eq!(answer.received.attachments[0].filename, "foto.png");
    }

    #[test]
    fn it_should_read_a_received_email_listed_without_its_body() {
        let email: ReceivedEmail = serde_json::from_str(
            r#"{ "id": "erc_1", "from": "ana@example.org", "subject": "Ayuda", "purged": true }"#,
        )
        .unwrap();
        assert!(email.text.is_none());
    }
}
