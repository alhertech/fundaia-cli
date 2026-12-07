use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::{OwoColorize, Style};
use serde_json::{Map, Value};

use super::contacts::audience_for;
use super::shared::{
    addresses, confirmed, done, hint, insert_list, insert_text, one_named, removed, status_style,
    status_word, text_from,
};
use crate::api::client::ApiClient;
use crate::api::models::email::EmailBroadcast;
use crate::commands::analytics::grouped;
use crate::commands::team::project_for;
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

const COUNTED: [&str; 11] = [
    "queued",
    "sending",
    "sent",
    "delivered",
    "delivery_delayed",
    "bounced",
    "complained",
    "failed",
    "canceled",
    "opened",
    "clicked",
];

#[derive(Args)]
pub struct BroadcastsArgs {
    #[command(subcommand)]
    command: Option<BroadcastsCommand>,
}

#[derive(Subcommand)]
enum BroadcastsCommand {
    /// Las difusiones del proyecto, la más nueva primero.
    List,

    /// Escribe una difusión en borrador; sale con `broadcasts send`.
    Create(BroadcastFields),

    /// Una difusión con cuántos correos se entregaron, rebotaron, se abrieron
    /// y recibieron clics.
    Show {
        /// Su nombre o su id.
        #[arg(value_name = "DIFUSIÓN")]
        broadcast: String,
    },

    /// Cambia lo que pases de un borrador y deja el resto como está.
    Update {
        /// Su nombre o su id.
        #[arg(value_name = "DIFUSIÓN")]
        broadcast: String,

        #[command(flatten)]
        fields: BroadcastFields,
    },

    /// Envía la difusión a los suscritos de su audiencia, ya o a una hora.
    Send {
        /// Su nombre o su id.
        #[arg(value_name = "DIFUSIÓN")]
        broadcast: String,

        /// Cuándo, hasta 30 días: 2026-11-03T09:00:00Z o "in 2 hours".
        #[arg(long, value_name = "CUÁNDO")]
        at: Option<String>,
    },

    /// Deja de programar una difusión: vuelve a borrador.
    Cancel {
        /// Su nombre o su id.
        #[arg(value_name = "DIFUSIÓN")]
        broadcast: String,
    },

    /// Manda una prueba a una dirección, con Nombre y Apellido de ejemplo.
    Test {
        /// Su nombre o su id.
        #[arg(value_name = "DIFUSIÓN")]
        broadcast: String,

        /// Quién la recibe.
        #[arg(long, value_name = "DIRECCIÓN")]
        to: String,
    },

    /// Borra una difusión que no se esté enviando.
    Remove {
        /// Su nombre o su id.
        #[arg(value_name = "DIFUSIÓN")]
        broadcast: String,

        /// El nombre de la difusión, repetido.
        #[arg(long, value_name = "NOMBRE")]
        confirm: Option<String>,
    },
}

#[derive(Args)]
struct BroadcastFields {
    /// Su nombre, para encontrarla; no lo ve nadie más.
    #[arg(long, value_name = "NOMBRE")]
    name: Option<String>,

    /// A quién va: el nombre o el id de una audiencia.
    #[arg(long, value_name = "AUDIENCIA")]
    audience: Option<String>,

    /// Quién la envía, de un dominio verificado.
    #[arg(long, value_name = "REMITENTE")]
    from: Option<String>,

    /// El asunto.
    #[arg(long, value_name = "ASUNTO")]
    subject: Option<String>,

    /// A quién se responde; repite la opción para varios.
    #[arg(long = "reply-to", value_name = "DIRECCIÓN")]
    reply_to: Vec<String>,

    /// La línea que el buzón enseña tras el asunto.
    #[arg(long = "preview-text", value_name = "TEXTO")]
    preview_text: Option<String>,

    /// El cuerpo en HTML; {{{FIRST_NAME|amiga}}} y {{{UNSUBSCRIBE_URL}}}
    /// se rellenan por contacto.
    #[arg(long, value_name = "HTML", conflicts_with = "html_file")]
    html: Option<String>,

    /// El cuerpo en HTML, leído de un archivo; `-` lo lee de la entrada estándar.
    #[arg(long = "html-file", value_name = "ARCHIVO")]
    html_file: Option<PathBuf>,

    /// El cuerpo en texto plano.
    #[arg(long, value_name = "TEXTO", conflicts_with = "text_file")]
    text: Option<String>,

    /// El cuerpo en texto plano, leído de un archivo.
    #[arg(long = "text-file", value_name = "ARCHIVO")]
    text_file: Option<PathBuf>,
}

fn broadcast_body(
    fields: &BroadcastFields,
    audience_id: Option<&str>,
    html: Option<&str>,
    text: Option<&str>,
) -> Value {
    let mut body = Map::new();
    insert_text(&mut body, "name", fields.name.as_deref());
    insert_text(&mut body, "audienceId", audience_id);
    insert_text(&mut body, "from", fields.from.as_deref());
    insert_text(&mut body, "subject", fields.subject.as_deref());
    insert_list(&mut body, "replyTo", &fields.reply_to);
    insert_text(&mut body, "previewText", fields.preview_text.as_deref());
    insert_text(&mut body, "html", html);
    insert_text(&mut body, "text", text);
    Value::Object(body)
}

async fn body_of(client: &ApiClient, project_id: &str, fields: &BroadcastFields) -> Result<Value> {
    let html = text_from(fields.html.as_deref(), fields.html_file.as_deref())?;
    let text = text_from(fields.text.as_deref(), fields.text_file.as_deref())?;
    let audience_id = match fields.audience.as_deref() {
        Some(reference) => Some(audience_for(client, project_id, reference).await?.id),
        None => None,
    };
    Ok(broadcast_body(
        fields,
        audience_id.as_deref(),
        html.as_deref(),
        text.as_deref(),
    ))
}

fn broadcast_status_word(status: &str) -> &str {
    match status {
        "draft" => "borrador",
        "scheduled" => "programada",
        "queued" => "en cola",
        "sending" => "enviando",
        "sent" => "enviada",
        "canceled" => "cancelada",
        "failed" => "detenida",
        other => other,
    }
}

fn broadcast_style(status: &str) -> Style {
    match status {
        "draft" => theme::muted(),
        other => status_style(other),
    }
}

fn counts_rows(broadcast: &EmailBroadcast) -> Vec<(&'static str, u64)> {
    let Some(counts) = &broadcast.counts else {
        return Vec::new();
    };
    COUNTED
        .iter()
        .filter_map(|status| {
            counts
                .get(*status)
                .copied()
                .filter(|count| *count > 0)
                .map(|count| (*status, count))
        })
        .collect()
}

fn broadcast_named(broadcasts: Vec<EmailBroadcast>, reference: &str) -> Result<EmailBroadcast> {
    one_named(
        broadcasts,
        reference,
        |broadcast| vec![broadcast.id.clone(), broadcast.name.clone()],
        "una difusión",
    )
}

async fn broadcast_for(
    client: &ApiClient,
    project_id: &str,
    reference: &str,
) -> Result<EmailBroadcast> {
    broadcast_named(
        client.email_broadcasts(project_id).await?.body.broadcasts,
        reference,
    )
}

fn when_words(broadcast: &EmailBroadcast) -> String {
    match (
        broadcast.sent_at.as_deref(),
        broadcast.scheduled_at.as_deref(),
    ) {
        (Some(sent), _) => time::when(sent),
        (None, Some(at)) => format!("sale {}", time::until(at)),
        (None, None) => time::when(&broadcast.updated_at),
    }
}

fn status_line(broadcast: &EmailBroadcast) -> String {
    format!(
        "{} {} · {}",
        sanitise::plain(&broadcast.name).style(theme::strong()),
        sanitise::plain(broadcast_status_word(&broadcast.status))
            .style(broadcast_style(&broadcast.status)),
        when_words(broadcast).style(theme::muted())
    )
}

fn print_broadcast(broadcast: &EmailBroadcast) {
    println!();
    println!("  {}", status_line(broadcast));
    println!("  {}", broadcast.id.style(theme::muted()));
    if let Some(reason) = &broadcast.failure_reason {
        println!("  {}", sanitise::plain(reason).style(theme::warning()));
    }
    println!();
    for (label, value) in [
        ("asunto", sanitise::plain(&broadcast.subject)),
        ("de", sanitise::plain(&broadcast.from)),
        ("responder", addresses(&broadcast.reply_to)),
        ("vista", sanitise::plain(&broadcast.preview_text)),
        (
            "audiencia",
            broadcast.audience_id.clone().unwrap_or_default(),
        ),
        ("enviada a", grouped(broadcast.recipients)),
    ] {
        if !value.is_empty() && value != "0" {
            println!("  {:<10} {value}", label.style(theme::muted()));
        }
    }
    let rows = counts_rows(broadcast);
    if !rows.is_empty() {
        println!();
        let mut table = Table::new(&["estado", "correos"]);
        for (status, count) in rows {
            table.push(vec![
                Cell::styled(status_word(status), status_style(status)),
                Cell::plain(grouped(count)),
            ]);
        }
        table.print();
    }
    println!();
}

pub async fn run(
    client: &ApiClient,
    project: Option<&str>,
    args: BroadcastsArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    match args.command {
        None | Some(BroadcastsCommand::List) => {
            let answer = client.email_broadcasts(project_id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let mut table =
                Table::new(&["difusión", "estado", "asunto", "destinatarios", "cuándo"]);
            for broadcast in &answer.body.broadcasts {
                table.push(vec![
                    Cell::styled(broadcast.name.clone(), theme::strong()),
                    Cell::styled(
                        broadcast_status_word(&broadcast.status),
                        broadcast_style(&broadcast.status),
                    ),
                    Cell::plain(broadcast.subject.clone()),
                    Cell::plain(grouped(broadcast.recipients)),
                    Cell::styled(when_words(broadcast), theme::muted()),
                ]);
            }
            table.print_or(
                "  Ninguna difusión todavía: fundaia email broadcasts create --audience … --from … --subject …",
            );
            Ok(())
        }
        Some(BroadcastsCommand::Create(fields)) => {
            let body = body_of(client, project_id, &fields).await?;
            let answer = client.create_email_broadcast(project_id, &body).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let broadcast = &answer.body.broadcast;
            done(&status_line(broadcast));
            hint(&format!(
                "fundaia email broadcasts test {} --to <tu dirección>",
                broadcast.id
            ));
            Ok(())
        }
        Some(BroadcastsCommand::Show { broadcast }) => {
            let found = broadcast_for(client, project_id, &broadcast).await?;
            let answer = client.email_broadcast(project_id, &found.id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            print_broadcast(&answer.body.broadcast);
            Ok(())
        }
        Some(BroadcastsCommand::Update { broadcast, fields }) => {
            let body = body_of(client, project_id, &fields).await?;
            if body.as_object().is_none_or(Map::is_empty) {
                return Err(Refused::invalid(
                    "nada que cambiar: usa --name, --audience, --from, --subject, --reply-to, --preview-text, --html o --text",
                )
                .into());
            }
            let found = broadcast_for(client, project_id, &broadcast).await?;
            let answer = client
                .change_email_broadcast(project_id, &found.id, &body)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&status_line(&answer.body.broadcast));
            Ok(())
        }
        Some(BroadcastsCommand::Send { broadcast, at }) => {
            let found = broadcast_for(client, project_id, &broadcast).await?;
            let answer = client
                .send_email_broadcast(project_id, &found.id, at.as_deref().map(str::trim))
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&status_line(&answer.body.broadcast));
            if matches!(answer.body.broadcast.status.as_str(), "queued" | "sending") {
                hint("Sale por tandas en segundo plano y sigue tras un reinicio; `fundaia email broadcasts show` cuenta lo que lleva.");
            }
            Ok(())
        }
        Some(BroadcastsCommand::Cancel { broadcast }) => {
            let found = broadcast_for(client, project_id, &broadcast).await?;
            let answer = client.cancel_email_broadcast(project_id, &found.id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&status_line(&answer.body.broadcast));
            Ok(())
        }
        Some(BroadcastsCommand::Test { broadcast, to }) => {
            let found = broadcast_for(client, project_id, &broadcast).await?;
            let answer = client
                .test_email_broadcast(project_id, &found.id, to.trim())
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&format!(
                "prueba enviada a {} · {}",
                sanitise::plain(to.trim()).style(theme::strong()),
                answer.body.email_id.style(theme::muted())
            ));
            hint(&format!("fundaia email show {}", answer.body.email_id));
            Ok(())
        }
        Some(BroadcastsCommand::Remove { broadcast, confirm }) => {
            let found = broadcast_for(client, project_id, &broadcast).await?;
            confirmed(
                confirm.as_deref(),
                &[&found.name, &found.id],
                format!(
                    "borrar `{}` se lleva su contenido: repite su nombre con --confirm {}",
                    found.name, found.name
                ),
            )?;
            client.remove_email_broadcast(project_id, &found.id).await?;
            removed(
                format,
                &found.id,
                format!("difusión {} borrada", sanitise::plain(&found.name)),
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::email::EmailBroadcastAnswer;

    const BROADCAST: &str = r#"{ "broadcast": {
        "id": "emb_1", "name": "Novedades de octubre", "audienceId": "aud_1", "from": "hola@tienda.com",
        "subject": "Novedades", "replyTo": [], "previewText": "", "html": "<p>Hola</p>", "text": null,
        "status": "sent", "scheduledAt": null, "sentAt": "2026-10-20T10:00:00.000Z", "recipients": 120,
        "createdAt": "2026-10-19T10:00:00.000Z", "updatedAt": "2026-10-20T10:00:00.000Z",
        "counts": { "delivered": 118, "bounced": 2, "opened": 40, "clicked": 0 }
    } }"#;

    fn broadcast() -> EmailBroadcast {
        serde_json::from_str::<EmailBroadcastAnswer>(BROADCAST)
            .expect("the broadcast the server sends parses")
            .broadcast
    }

    #[test]
    fn it_should_count_only_what_happened() {
        assert_eq!(
            counts_rows(&broadcast()),
            [("delivered", 118), ("bounced", 2), ("opened", 40)]
        );
    }

    #[test]
    fn it_should_count_nothing_in_a_broadcast_listed_without_counts() {
        let mut broadcast = broadcast();
        broadcast.counts = None;
        assert!(counts_rows(&broadcast).is_empty());
    }

    #[test]
    fn it_should_call_a_draft_a_draft() {
        assert_eq!(broadcast_status_word("draft"), "borrador");
    }

    #[test]
    fn it_should_send_only_the_broadcast_fields_given() {
        let fields = BroadcastFields {
            name: Some("Octubre".to_owned()),
            audience: Some("Clientes".to_owned()),
            from: None,
            subject: Some("Novedades".to_owned()),
            reply_to: Vec::new(),
            preview_text: None,
            html: None,
            html_file: None,
            text: None,
            text_file: None,
        };
        assert_eq!(
            broadcast_body(&fields, Some("aud_1"), Some("<p>Hola</p>"), None),
            serde_json::json!({ "name": "Octubre", "audienceId": "aud_1", "subject": "Novedades", "html": "<p>Hola</p>" })
        );
    }
}
