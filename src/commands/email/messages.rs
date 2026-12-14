use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use base64::Engine;
use clap::Args;
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use super::shared::{
    addresses, attachment_named, done, hint, insert_list, insert_text, object_of, pair_of,
    print_body, save_file, status_style, status_word, text_from,
};
use crate::api::client::{ApiClient, EmailFilter};
use crate::api::models::email::{EmailDetail, EmailEvent, EmailMessage};
use crate::commands::team::project_for;
use crate::commands::upload::human_size;
use crate::output::Format;
use crate::render::table::{truncate, Cell, Table};
use crate::render::{sanitise, theme, time};

const STATUSES: [&str; 10] = [
    "queued",
    "scheduled",
    "sending",
    "sent",
    "delivered",
    "delivery_delayed",
    "bounced",
    "complained",
    "failed",
    "canceled",
];

#[derive(Args)]
pub struct SendArgs {
    /// Quién lo envía, de un dominio verificado, como hola@tienda.com o
    /// "Tienda <hola@tienda.com>". Con --template, el de la plantilla si no
    /// dices otro.
    #[arg(long, value_name = "REMITENTE")]
    from: Option<String>,

    /// Para quién; repite la opción para cada destinatario.
    #[arg(long, required = true, value_name = "DIRECCIÓN")]
    to: Vec<String>,

    /// Con copia; repite la opción para cada uno.
    #[arg(long, value_name = "DIRECCIÓN")]
    cc: Vec<String>,

    /// Con copia oculta; repite la opción para cada uno.
    #[arg(long, value_name = "DIRECCIÓN")]
    bcc: Vec<String>,

    /// A quién se responde; repite la opción para varios.
    #[arg(long = "reply-to", value_name = "DIRECCIÓN")]
    reply_to: Vec<String>,

    /// El asunto. Con --template, el de la plantilla.
    #[arg(long, value_name = "ASUNTO")]
    subject: Option<String>,

    /// El cuerpo en HTML.
    #[arg(long, value_name = "HTML", conflicts_with = "html_file")]
    html: Option<String>,

    /// El cuerpo en HTML, leído de un archivo; `-` lo lee de la entrada estándar.
    #[arg(long = "html-file", value_name = "ARCHIVO")]
    html_file: Option<PathBuf>,

    /// El cuerpo en texto plano.
    #[arg(long, value_name = "TEXTO", conflicts_with = "text_file")]
    text: Option<String>,

    /// El cuerpo en texto plano, leído de un archivo; `-` lo lee de la entrada
    /// estándar.
    #[arg(long = "text-file", value_name = "ARCHIVO")]
    text_file: Option<PathBuf>,

    /// Adjunta un archivo; repite la opción para cada uno.
    #[arg(long = "attach", value_name = "ARCHIVO")]
    attachments: Vec<PathBuf>,

    /// Una etiqueta para encontrarlo luego y en los webhooks, como
    /// categoria=pedido; repite la opción para varias.
    #[arg(long = "tag", value_name = "NOMBRE=VALOR")]
    tags: Vec<String>,

    /// Una cabecera más, como X-Entity-Ref-ID=42; repite la opción para varias.
    #[arg(long = "header", value_name = "NOMBRE=VALOR")]
    headers: Vec<String>,

    /// Cuándo sale, hasta 30 días, como 2026-11-03T09:00:00Z o "in 10 minutes".
    #[arg(long, value_name = "CUÁNDO")]
    schedule: Option<String>,

    /// Una plantilla publicada, por id o alias, en vez de asunto y cuerpo.
    #[arg(long, value_name = "PLANTILLA")]
    template: Option<String>,

    /// Una variable de la plantilla, como nombre=Ana; repite la opción para
    /// cada una.
    #[arg(long = "var", value_name = "CLAVE=VALOR", requires = "template")]
    variables: Vec<String>,

    /// Una clave para no enviarlo dos veces, porque repetir el envío con la misma
    /// clave devuelve el correo de la primera vez.
    #[arg(long = "idempotency-key", value_name = "CLAVE")]
    idempotency_key: Option<String>,
}

#[derive(Args)]
pub struct ListArgs {
    /// Solo los que están así.
    #[arg(long, value_name = "ESTADO", value_parser = STATUSES)]
    status: Option<String>,

    /// Palabras del asunto, una dirección o un id.
    #[arg(long, value_name = "PALABRAS")]
    search: Option<String>,

    /// Los anteriores a este correo (su id), para seguir hacia atrás.
    #[arg(long, value_name = "CORREO")]
    before: Option<String>,

    /// Cuántos, como mucho (hasta 100).
    #[arg(long, value_name = "N")]
    limit: Option<u32>,
}

#[derive(Args)]
pub struct ShowArgs {
    /// El correo, por su id.
    #[arg(value_name = "CORREO")]
    email: String,

    /// Imprime solo el HTML, para guardarlo o abrirlo en un navegador.
    #[arg(long)]
    html: bool,
}

#[derive(Args)]
pub struct AttachmentArgs {
    /// El correo, por su id.
    #[arg(value_name = "CORREO")]
    email: String,

    /// El adjunto, por su nombre o su posición (0, 1…).
    #[arg(value_name = "ADJUNTO")]
    attachment: String,

    /// Dónde guardarlo, en vez de la salida estándar.
    #[arg(long, short, value_name = "ARCHIVO")]
    output: Option<PathBuf>,
}

struct Attachment {
    filename: String,
    content: Vec<u8>,
}

struct Composed {
    html: Option<String>,
    text: Option<String>,
    attachments: Vec<Attachment>,
}

fn attachment_from(path: &Path) -> Result<Attachment> {
    let content =
        std::fs::read(path).with_context(|| format!("no se pudo leer {}", path.display()))?;
    let filename = path.file_name().map_or_else(
        || "adjunto".to_owned(),
        |name| name.to_string_lossy().into_owned(),
    );
    Ok(Attachment { filename, content })
}

fn composed(args: &SendArgs) -> Result<Composed> {
    Ok(Composed {
        html: text_from(args.html.as_deref(), args.html_file.as_deref())?,
        text: text_from(args.text.as_deref(), args.text_file.as_deref())?,
        attachments: args
            .attachments
            .iter()
            .map(|path| attachment_from(path))
            .collect::<Result<_>>()?,
    })
}

fn send_body(args: &SendArgs, content: &Composed) -> Result<Value> {
    let mut body = Map::new();
    insert_text(&mut body, "from", args.from.as_deref());
    insert_list(&mut body, "to", &args.to);
    insert_list(&mut body, "cc", &args.cc);
    insert_list(&mut body, "bcc", &args.bcc);
    insert_list(&mut body, "replyTo", &args.reply_to);
    insert_text(&mut body, "subject", args.subject.as_deref());
    insert_text(&mut body, "html", content.html.as_deref());
    insert_text(&mut body, "text", content.text.as_deref());
    insert_text(&mut body, "scheduledAt", args.schedule.as_deref());

    if !args.tags.is_empty() {
        let tags = args
            .tags
            .iter()
            .map(|tag| pair_of(tag, "una etiqueta"))
            .map(|pair| {
                pair.map(|(name, value)| serde_json::json!({ "name": name, "value": value }))
            })
            .collect::<Result<Vec<Value>>>()?;
        body.insert("tags".into(), tags.into());
    }
    if !args.headers.is_empty() {
        body.insert(
            "headers".into(),
            Value::Object(object_of(&args.headers, "una cabecera")?),
        );
    }
    if !content.attachments.is_empty() {
        let attachments: Vec<Value> = content
            .attachments
            .iter()
            .map(|attachment| {
                serde_json::json!({
                    "filename": attachment.filename,
                    "content": base64::engine::general_purpose::STANDARD.encode(&attachment.content),
                })
            })
            .collect();
        body.insert("attachments".into(), attachments.into());
    }
    if let Some(template) = args.template.as_deref() {
        body.insert(
            "template".into(),
            serde_json::json!({
                "id": template,
                "variables": Value::Object(object_of(&args.variables, "una variable")?),
            }),
        );
    }
    Ok(Value::Object(body))
}

fn when_words(message: &EmailMessage) -> String {
    match (message.status.as_str(), message.scheduled_at.as_deref()) {
        ("scheduled", Some(at)) => format!("sale {}", time::until(at)),
        _ => time::when(message.sent_at.as_deref().unwrap_or(&message.created_at)),
    }
}

fn status_line(message: &EmailMessage) -> String {
    let mut line = format!(
        "{} ({})",
        sanitise::plain(status_word(&message.status)).style(status_style(&message.status)),
        message.id.style(theme::muted())
    );
    if let (Some(at), "scheduled") = (message.scheduled_at.as_deref(), message.status.as_str()) {
        line.push_str(&format!(
            ", {}",
            format!("sale {} ({at})", time::until(at)).style(theme::muted())
        ));
    }
    line
}

pub async fn send(
    client: &ApiClient,
    project: Option<&str>,
    args: &SendArgs,
    format: Format,
) -> Result<()> {
    let body = send_body(args, &composed(args)?)?;
    let project = project_for(client, project).await?;
    let answer = client
        .send_email(&project.id, &body, args.idempotency_key.as_deref())
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let message = &answer.body.message;
    done(&status_line(message));
    hint(&format!("fundaia email show {}", message.id));
    Ok(())
}

pub async fn list(
    client: &ApiClient,
    project: Option<&str>,
    args: &ListArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client
        .emails(
            &project.id,
            &EmailFilter {
                status: args.status.as_deref(),
                search: args.search.as_deref(),
                before: args.before.as_deref(),
                limit: args.limit,
            },
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let page = &answer.body;
    let mut table = Table::new(&["correo", "estado", "para", "asunto", "cuándo"]);
    for message in &page.messages {
        table.push(vec![
            Cell::styled(message.id.clone(), theme::muted()),
            Cell::styled(status_word(&message.status), status_style(&message.status)),
            Cell::plain(truncate(&message.to.join(", "), 32)),
            Cell::plain(truncate(&message.subject, 48)),
            Cell::styled(when_words(message), theme::muted()),
        ]);
    }
    table.print_or(
        "  Ningún correo todavía. Envía uno con fundaia email send --from … --to … --subject …",
    );
    if page.has_more {
        if let Some(last) = page.messages.last() {
            hint(&format!(
                "Los más antiguos se ven con fundaia email list --before {}",
                last.id
            ));
        }
    }
    Ok(())
}

fn event_detail(event: &EmailEvent) -> String {
    ["response", "reason", "link", "scheduledAt"]
        .iter()
        .filter_map(|key| event.detail.get(*key).and_then(Value::as_str))
        .filter(|text| !text.is_empty())
        .map(sanitise::plain)
        .collect::<Vec<_>>()
        .join(", ")
}

fn print_field(label: &str, value: &str) {
    if !value.is_empty() {
        println!("  {:<10} {}", label.style(theme::muted()), value);
    }
}

fn print_detail(detail: &EmailDetail) {
    let message = &detail.message;
    println!();
    println!(
        "  {}",
        sanitise::plain(&message.subject).style(theme::strong())
    );
    println!("  {}", status_line(message));
    println!();
    print_field("de", &sanitise::plain(&message.from));
    print_field("para", &addresses(&message.to));
    print_field("cc", &addresses(&message.cc));
    print_field("cco", &addresses(&message.bcc));
    print_field("responder", &addresses(&message.reply_to));
    print_field("creado", &time::when(&message.created_at));
    if let Some(sent) = message.sent_at.as_deref() {
        print_field("salió", &time::when(sent));
    }
    let tags: Vec<String> = message
        .tags
        .iter()
        .map(|tag| sanitise::plain(&format!("{}={}", tag.name, tag.value)))
        .collect();
    print_field("etiquetas", &tags.join(", "));
    print_field(
        "plantilla",
        message.template_id.as_deref().unwrap_or_default(),
    );
    print_field(
        "difusión",
        message.broadcast_id.as_deref().unwrap_or_default(),
    );
    print_field("tamaño", &human_size(message.size_bytes));
    let attachments: Vec<String> = detail
        .attachments
        .iter()
        .map(|one| {
            format!(
                "{} ({})",
                sanitise::plain(&one.filename),
                human_size(one.size_bytes)
            )
        })
        .collect();
    print_field("adjuntos", &attachments.join(", "));

    if !detail.recipients.is_empty() {
        println!();
        let mut table = Table::new(&["destinatario", "", "estado", "intentos", "respuesta"]);
        for recipient in &detail.recipients {
            table.push(vec![
                Cell::plain(recipient.address.clone()),
                Cell::styled(recipient.kind.clone(), theme::muted()),
                Cell::styled(
                    status_word(&recipient.status),
                    status_style(&recipient.status),
                ),
                Cell::plain(recipient.attempts.to_string()),
                Cell::styled(
                    truncate(recipient.last_response.as_deref().unwrap_or_default(), 60),
                    theme::muted(),
                ),
            ]);
        }
        table.print();
    }

    if !detail.events.is_empty() {
        println!();
        let mut table = Table::new(&["cuándo", "qué", "quién", "detalle"]);
        for event in &detail.events {
            table.push(vec![
                Cell::styled(time::when(&event.at), theme::muted()),
                Cell::styled(status_word(&event.kind), status_style(&event.kind)),
                Cell::plain(event.recipient.clone().unwrap_or_default()),
                Cell::styled(truncate(&event_detail(event), 60), theme::muted()),
            ]);
        }
        table.print();
    }

    println!();
    if message.purged {
        hint("El contenido ya no se guarda porque pasó el tiempo que lo conserva tu plan.");
    } else if let Some(text) = detail
        .text
        .as_deref()
        .filter(|text| !text.trim().is_empty())
    {
        print_body(text);
    } else if detail.html.is_some() {
        hint(&format!(
            "Solo tiene HTML. Míralo con fundaia email show {} --html",
            message.id
        ));
    }
}

pub async fn show(
    client: &ApiClient,
    project: Option<&str>,
    args: &ShowArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client.email(&project.id, args.email.trim()).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let detail = &answer.body.message;
    if args.html {
        println!(
            "{}",
            sanitise::plain(detail.html.as_deref().unwrap_or_default())
        );
        return Ok(());
    }
    print_detail(detail);
    Ok(())
}

pub async fn attachment(
    client: &ApiClient,
    project: Option<&str>,
    args: &AttachmentArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let detail = client
        .email(&project.id, args.email.trim())
        .await?
        .body
        .message;
    let found = attachment_named(detail.attachments, &args.attachment)?;
    let bytes = client
        .sent_attachment(&project.id, &detail.message.id, found.position)
        .await?;
    let mut described = Map::new();
    described.insert("id".into(), detail.message.id.into());
    described.insert("attachment".into(), found.filename.into());
    save_file(&bytes, args.output.as_deref(), described, format)
}

pub async fn cancel(
    client: &ApiClient,
    project: Option<&str>,
    email: &str,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client.cancel_email(&project.id, email.trim()).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    done(&status_line(&answer.body.message));
    Ok(())
}

pub async fn reschedule(
    client: &ApiClient,
    project: Option<&str>,
    email: &str,
    at: &str,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client
        .reschedule_email(&project.id, email.trim(), at.trim())
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    done(&status_line(&answer.body.message));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::email::EmailDetailAnswer;
    use clap::Parser;

    #[derive(Parser)]
    struct Probe {
        #[command(flatten)]
        send: SendArgs,
    }

    fn send_args(arguments: &[&str]) -> SendArgs {
        Probe::try_parse_from(std::iter::once("send").chain(arguments.iter().copied()))
            .expect("the arguments parse")
            .send
    }

    fn nothing_attached() -> Composed {
        Composed {
            html: None,
            text: None,
            attachments: Vec::new(),
        }
    }

    #[test]
    fn it_should_send_every_recipient_given() {
        let args = send_args(&["--to", "ana@example.org", "--to", "luis@example.org"]);
        let body = send_body(&args, &nothing_attached()).unwrap();
        assert_eq!(
            body["to"],
            serde_json::json!(["ana@example.org", "luis@example.org"])
        );
    }

    #[test]
    fn it_should_leave_out_what_was_not_given() {
        let args = send_args(&["--to", "ana@example.org", "--subject", "Hola"]);
        let body = send_body(&args, &nothing_attached()).unwrap();
        assert_eq!(
            body,
            serde_json::json!({ "to": ["ana@example.org"], "subject": "Hola" })
        );
    }

    #[test]
    fn it_should_send_tags_as_names_and_values() {
        let args = send_args(&["--to", "a@b.c", "--tag", "categoria=pedido"]);
        let body = send_body(&args, &nothing_attached()).unwrap();
        assert_eq!(
            body["tags"],
            serde_json::json!([{ "name": "categoria", "value": "pedido" }])
        );
    }

    #[test]
    fn it_should_send_headers_as_an_object() {
        let args = send_args(&["--to", "a@b.c", "--header", "X-Entity-Ref-ID=42"]);
        let body = send_body(&args, &nothing_attached()).unwrap();
        assert_eq!(
            body["headers"],
            serde_json::json!({ "X-Entity-Ref-ID": "42" })
        );
    }

    #[test]
    fn it_should_send_an_attachment_in_base64_with_its_name() {
        let args = send_args(&["--to", "a@b.c"]);
        let content = Composed {
            attachments: vec![Attachment {
                filename: "factura.txt".to_owned(),
                content: b"hola".to_vec(),
            }],
            ..nothing_attached()
        };
        let body = send_body(&args, &content).unwrap();
        assert_eq!(
            body["attachments"],
            serde_json::json!([{ "filename": "factura.txt", "content": "aG9sYQ==" }])
        );
    }

    #[test]
    fn it_should_fill_a_template_with_its_variables() {
        let args = send_args(&[
            "--to",
            "a@b.c",
            "--template",
            "bienvenida",
            "--var",
            "nombre=Ana",
        ]);
        let body = send_body(&args, &nothing_attached()).unwrap();
        assert_eq!(
            body["template"],
            serde_json::json!({ "id": "bienvenida", "variables": { "nombre": "Ana" } })
        );
    }

    #[test]
    fn it_should_pass_a_schedule_in_words_to_the_server() {
        let args = send_args(&["--to", "a@b.c", "--schedule", "in 10 minutes"]);
        let body = send_body(&args, &nothing_attached()).unwrap();
        assert_eq!(body["scheduledAt"], "in 10 minutes");
    }

    #[test]
    fn it_should_refuse_a_variable_without_a_template() {
        assert!(Probe::try_parse_from(["send", "--to", "a@b.c", "--var", "a=b"]).is_err());
    }

    #[test]
    fn it_should_refuse_both_html_and_an_html_file() {
        assert!(Probe::try_parse_from([
            "send",
            "--to",
            "a@b.c",
            "--html",
            "<p>x</p>",
            "--html-file",
            "x.html"
        ])
        .is_err());
    }

    #[test]
    fn it_should_refuse_a_tag_without_a_value() {
        let args = send_args(&["--to", "a@b.c", "--tag", "pedido"]);
        assert!(send_body(&args, &nothing_attached()).is_err());
    }

    const DETAIL: &str = r#"{ "message": {
        "id": "eml_1", "source": "api", "from": "Tienda <hola@tienda.com>", "to": ["ana@example.org"],
        "cc": [], "bcc": [], "replyTo": [], "subject": "Tu pedido", "status": "delivered",
        "lastEvent": "delivered", "tags": [{ "name": "categoria", "value": "pedido" }],
        "broadcastId": null, "templateId": null, "domainId": "edm_1", "apiKeyId": null,
        "openTracking": false, "clickTracking": false, "sizeBytes": 2048, "scheduledAt": null,
        "createdAt": "2026-10-20T10:00:00.000Z", "sentAt": "2026-10-20T10:00:01.000Z", "purged": false,
        "html": "<p>Gracias</p>", "text": null, "headers": {}, "messageIdHeader": "<eml_1@tienda.com>",
        "recipients": [{ "address": "ana@example.org", "kind": "to", "status": "delivered", "attempts": 1,
            "nextAttemptAt": null, "lastResponse": "250 2.0.0 OK", "remoteHost": "mx.example.org",
            "deliveredAt": "2026-10-20T10:00:02.000Z", "openedAt": null, "clickedAt": null }],
        "attachments": [],
        "events": [{ "type": "delivered", "recipient": "ana@example.org",
            "detail": { "response": "250 2.0.0 OK" }, "at": "2026-10-20T10:00:02.000Z" }]
    } }"#;

    fn detail() -> EmailDetail {
        serde_json::from_str::<EmailDetailAnswer>(DETAIL)
            .expect("the detail the server sends parses")
            .message
    }

    #[test]
    fn it_should_read_the_message_fields_beside_its_detail() {
        assert_eq!(detail().message.subject, "Tu pedido");
    }

    #[test]
    fn it_should_tell_an_event_by_what_the_server_answered() {
        assert_eq!(event_detail(&detail().events[0]), "250 2.0.0 OK");
    }

    #[test]
    fn it_should_say_when_a_scheduled_email_leaves() {
        let mut message = detail().message;
        message.status = "scheduled".to_owned();
        message.scheduled_at = Some("2999-01-01T00:00:00.000Z".to_owned());
        assert!(when_words(&message).starts_with("sale en "));
    }
}
