use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde_json::{json, Value};

use crate::api::client::ApiClient;
use crate::output::Format;
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;

const BASE: &str = "/api/infra/legal-notices";

#[derive(Args)]
pub struct LegalNoticesArgs {
    #[command(subcommand)]
    command: LegalNoticesCommand,
}

#[derive(Subcommand)]
enum LegalNoticesCommand {
    /// Los avisos de cambios en las condiciones, la privacidad o un precio,
    /// con sus fechas y cuántos han salido, están pendientes o fallaron. Solo
    /// para quien administra la instancia.
    #[command(alias = "lista")]
    List,

    /// Un aviso y su registro, es decir, a qué espacio fue, a qué dirección,
    /// en qué idioma, si era empresa o particular, qué versión había aceptado
    /// y cuándo salió.
    #[command(alias = "ver")]
    Show { notice: String },

    /// Prepara un aviso como borrador desde un fichero JSON. No manda nada.
    ///
    /// Los textos van en español y en inglés, y la entrada en vigor, al menos
    /// 30 días después de la publicación.
    #[command(alias = "crear")]
    Create {
        /// El fichero JSON del aviso.
        #[arg(long, value_name = "FICHERO")]
        file: String,
    },

    /// Sustituye un borrador por lo que diga el fichero. Un aviso que ya salió
    /// no cambia, ni uno con un envío programado o saliendo (cancélalo antes
    /// con unschedule), para que salga siempre lo que se confirmó.
    Update {
        notice: String,
        /// El fichero JSON del aviso.
        #[arg(long, value_name = "FICHERO")]
        file: String,
    },

    /// Borra un borrador, confirmado con su id.
    Rm {
        notice: String,
        /// El id del aviso otra vez.
        #[arg(long)]
        confirm: String,
    },

    /// Los espacios con plan y si este aviso les llega, con su correo de
    /// facturación, idioma, si son empresa o particular y la versión que
    /// aceptaron. Al final, con qué número se confirma el envío.
    #[command(alias = "destinatarios")]
    Recipients { notice: String },

    /// El correo tal como le llega a una empresa o a un particular. No manda
    /// nada.
    #[command(alias = "previa")]
    Preview {
        notice: String,
        #[command(flatten)]
        audience: Audience,
        /// El HTML en vez del texto.
        #[arg(long)]
        html: bool,
    },

    /// Manda una prueba a una dirección, con Prueba delante del asunto. No
    /// cuenta como aviso.
    #[command(alias = "prueba")]
    Test {
        notice: String,
        /// La dirección que recibe la prueba.
        #[arg(long)]
        to: String,
        #[command(flatten)]
        audience: Audience,
    },

    /// Manda el aviso de verdad a cada espacio que le falta, confirmado con el
    /// número de espacios que da `recipients`. Nunca dos veces al mismo.
    #[command(alias = "mandar")]
    Send {
        notice: String,
        /// El número de espacios que lo van a recibir.
        #[arg(long)]
        confirm: u32,
    },

    /// Apunta que un espacio ya recibió este aviso fuera de Fundaia, para que
    /// conste y no se le mande otra vez. No manda nada.
    #[command(alias = "apuntar")]
    Record {
        notice: String,
        /// El id del espacio (wsp_…).
        #[arg(long)]
        workspace: String,
        /// La dirección a la que fue.
        #[arg(long)]
        email: String,
        /// Cuándo salió, en ISO 8601.
        #[arg(long = "sent-at", value_name = "MOMENTO")]
        sent_at: String,
        #[command(flatten)]
        audience: Audience,
        /// La versión de las condiciones que había aceptado, AAAA-MM-DD.
        #[arg(long, value_name = "VERSION")]
        accepted: Option<String>,
    },

    /// Vuelve a poner en cola un envío que falló.
    #[command(alias = "reintentar")]
    Retry { notice: String, workspace: String },

    /// Programa el aviso para que salga de verdad a una hora, confirmado con
    /// el número de espacios que da `recipients`, como `send`.
    ///
    /// La hora va en hora de Madrid (2027-01-05 09:00), con su zona en ISO
    /// 8601 o como una duración (4h, 2d), como mucho a 30 días. A esa hora se
    /// vuelven a contar los espacios y, si no coinciden o el aviso ya no puede
    /// salir, no sale nada y se avisa a los administradores por correo.
    #[command(alias = "programar")]
    Schedule {
        notice: String,
        /// Cuándo sale, en hora de Madrid.
        #[arg(long, value_name = "MOMENTO")]
        at: String,
        /// El número de espacios que lo van a recibir.
        #[arg(long)]
        confirm: u32,
    },

    /// Cambia la hora del envío programado de un aviso mientras espera.
    #[command(alias = "reprogramar")]
    Reschedule {
        notice: String,
        /// La hora nueva, en hora de Madrid.
        #[arg(long, value_name = "MOMENTO")]
        at: String,
        /// El número de espacios nuevo, si ha cambiado desde que se programó.
        #[arg(long)]
        confirm: Option<u32>,
    },

    /// Cancela el envío programado de un aviso. No sale nada y el aviso
    /// sigue como estaba.
    #[command(alias = "desprogramar")]
    Unschedule { notice: String },

    /// Los envíos programados de los avisos, con su hora, a cuántos espacios
    /// van, quién los programó y, si se retuvieron, por qué.
    #[command(alias = "programados")]
    Scheduled {
        /// También los que ya salieron, se cancelaron o se retuvieron.
        #[arg(long)]
        all: bool,
    },
}

#[derive(Args)]
struct Audience {
    /// business (empresa) o consumer (particular).
    #[arg(long, default_value = "business", value_parser = ["business", "consumer"])]
    party: String,
    /// es o en.
    #[arg(long, default_value = "es", value_parser = ["es", "en"])]
    language: String,
    /// Cómo recibe hoy las facturas, pdf o paper.
    #[arg(long, default_value = "pdf", value_parser = ["pdf", "paper"])]
    invoices: String,
}

fn reference(value: &str) -> String {
    utf8_percent_encode(value, NON_ALPHANUMERIC).to_string()
}

fn notice_path(notice: &str) -> String {
    format!("{BASE}/{}", reference(notice))
}

fn read_file(path: &str) -> Result<Value> {
    let text = std::fs::read_to_string(path).with_context(|| format!("no se puede leer {path}"))?;
    serde_json::from_str(&text).with_context(|| format!("{path} no es JSON"))
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

fn count(value: &Value, key: &str) -> u64 {
    value.get(key).and_then(Value::as_u64).unwrap_or(0)
}

pub fn kind_words(kind: &str) -> &'static str {
    match kind {
        "terms" => "condiciones",
        "privacy" => "privacidad",
        "price" => "precio",
        _ => "otro",
    }
}

pub fn party_words(party: &str) -> &'static str {
    if party == "consumer" {
        "particular"
    } else {
        "empresa"
    }
}

pub fn invoice_words(delivery: &str) -> &'static str {
    match delivery {
        "paper" => "papel",
        "pdf" => "PDF",
        _ => "",
    }
}

pub fn status_cell(status: &str) -> Cell {
    match status {
        "sent" => Cell::styled("enviado", theme::success()),
        "pending" => Cell::styled("pendiente", theme::warning()),
        "failed" => Cell::styled("falló", theme::danger()),
        other => Cell::plain(sanitise::plain(other)),
    }
}

pub fn left_out_words(reason: &str) -> &'static str {
    match reason {
        "already-accepted" => "ya aceptó la versión nueva",
        "party-not-addressed" => "el aviso no es para su caso",
        "no-email" => "no tiene correo",
        "contract-unread" => "no se pudo leer su contrato",
        "other-plan" => "tiene otro plan",
        _ => "fuera",
    }
}

fn notices_table(notices: &[Value]) -> Table {
    let mut table = Table::new(&[
        "ID",
        "TIPO",
        "PUBLICADO",
        "EN VIGOR",
        "ENVIADOS",
        "PENDIENTES",
        "FALLIDOS",
    ]);
    for notice in notices {
        let deliveries = notice.get("deliveries").cloned().unwrap_or(Value::Null);
        table.push(vec![
            Cell::styled(sanitise::plain(field(notice, "id")), theme::strong()),
            Cell::plain(kind_words(field(notice, "kind"))),
            Cell::plain(sanitise::plain(field(notice, "publishedOn"))),
            Cell::plain(sanitise::plain(field(notice, "effectiveOn"))),
            Cell::plain(count(&deliveries, "sent").to_string()),
            Cell::plain(count(&deliveries, "pending").to_string()),
            Cell::plain(count(&deliveries, "failed").to_string()),
        ]);
    }
    table
}

fn deliveries_table(deliveries: &[Value]) -> Table {
    let mut table = Table::new(&[
        "ESPACIO", "CORREO", "IDIOMA", "CASO", "ACEPTADA", "VÍA", "ESTADO", "SALIÓ",
    ]);
    for delivery in deliveries {
        table.push(vec![
            Cell::styled(
                sanitise::plain(field(delivery, "workspaceName")),
                theme::strong(),
            ),
            Cell::plain(sanitise::plain(field(delivery, "email"))),
            Cell::plain(sanitise::plain(field(delivery, "language"))),
            Cell::plain(party_words(field(delivery, "party"))),
            Cell::plain(sanitise::plain(field(delivery, "acceptedVersion"))),
            Cell::plain(if field(delivery, "channel") == "outside" {
                "a mano"
            } else {
                "Fundaia"
            }),
            status_cell(field(delivery, "status")),
            Cell::plain(sanitise::plain(field(delivery, "sentAt"))),
        ]);
    }
    table
}

fn recipients_table(recipients: &[Value]) -> Table {
    let mut table = Table::new(&[
        "ESPACIO", "CORREO", "IDIOMA", "CASO", "FACTURAS", "ACEPTADA", "QUEDA",
    ]);
    for recipient in recipients {
        let left_out = field(recipient, "leftOut");
        let delivered = recipient
            .get("delivered")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let standing = if delivered {
            Cell::styled("ya lo tiene", theme::muted())
        } else if left_out.is_empty() {
            Cell::styled("lo recibe", theme::success())
        } else {
            Cell::styled(left_out_words(left_out), theme::muted())
        };
        table.push(vec![
            Cell::styled(
                sanitise::plain(field(recipient, "workspaceName")),
                theme::strong(),
            ),
            Cell::plain(sanitise::plain(field(recipient, "email"))),
            Cell::plain(sanitise::plain(field(recipient, "language"))),
            Cell::plain(party_words(field(recipient, "party"))),
            Cell::plain(invoice_words(field(recipient, "invoiceDelivery"))),
            Cell::plain(sanitise::plain(field(recipient, "acceptedVersion"))),
            standing,
        ]);
    }
    table
}

pub fn send_status_words(status: &str) -> &'static str {
    match status {
        "scheduled" => "programado",
        "sending" => "saliendo",
        "sent" => "salió",
        "cancelled" => "cancelado",
        "held" => "retenido",
        _ => "otro",
    }
}

fn send_status_cell(status: &str) -> Cell {
    let words = send_status_words(status);
    match status {
        "sent" => Cell::styled(words, theme::success()),
        "cancelled" => Cell::styled(words, theme::muted()),
        "held" => Cell::styled(words, theme::danger()),
        _ => Cell::styled(words, theme::warning()),
    }
}

fn scheduled_table(sends: &[Value]) -> Table {
    let mut table = Table::new(&["AVISO", "SALE", "ESPACIOS", "ESTADO", "PROGRAMÓ", "MOTIVO"]);
    for send in sends {
        let hold = send.get("hold").cloned().unwrap_or(Value::Null);
        let scheduled_by = match field(send, "scheduledByName") {
            "" => field(send, "scheduledBy"),
            name => name,
        };
        table.push(vec![
            Cell::styled(sanitise::plain(field(send, "subjectId")), theme::strong()),
            Cell::plain(sanitise::plain(field(send, "sendAtInMadrid"))),
            Cell::plain(count(send, "confirmed").to_string()),
            send_status_cell(field(send, "status")),
            Cell::plain(sanitise::plain(scheduled_by)),
            Cell::plain(sanitise::plain(field(&hold, "message"))),
        ]);
    }
    table
}

fn scheduled_line(answer: &Value) -> String {
    let scheduled = answer.get("scheduled").cloned().unwrap_or(Value::Null);
    format!(
        "Sale {} hacia {} espacios.",
        sanitise::plain(field(&scheduled, "sendAtInMadrid")),
        count(&scheduled, "confirmed")
    )
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub async fn run(client: &ApiClient, args: LegalNoticesArgs, format: Format) -> Result<()> {
    match args.command {
        LegalNoticesCommand::List => {
            let answer = client.get_answer::<Value>(BASE).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            notices_table(array(&answer.body, "notices"))
                .print_or("Todavía no hay ningún aviso legal.".style(theme::muted()));
        }
        LegalNoticesCommand::Show { notice } => {
            let answer = client.get_answer::<Value>(&notice_path(&notice)).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let body = &answer.body;
            let summary = body.get("notice").cloned().unwrap_or(Value::Null);
            notices_table(std::slice::from_ref(&summary)).print();
            println!();
            deliveries_table(array(body, "deliveries")).print_or(
                "Este aviso todavía no ha salido hacia ningún espacio.".style(theme::muted()),
            );
        }
        LegalNoticesCommand::Create { file } => {
            let answer = client
                .post_answer::<Value, Value>(BASE, &read_file(&file)?)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let id = answer
                .body
                .get("notice")
                .map(|notice| field(notice, "id"))
                .unwrap_or("");
            println!(
                "Borrador {} preparado. No ha salido nada.",
                sanitise::plain(id).style(theme::strong())
            );
        }
        LegalNoticesCommand::Update { notice, file } => {
            let answer = client
                .patch_for::<Value, Value>(&notice_path(&notice), &read_file(&file)?)
                .await?;
            if format.answered_in_json(&answer) {
                return Ok(());
            }
            println!("Borrador {} cambiado.", sanitise::plain(&notice));
        }
        LegalNoticesCommand::Rm { notice, confirm } => {
            client
                .delete(&format!(
                    "{}?confirm={}",
                    notice_path(&notice),
                    reference(&confirm)
                ))
                .await?;
            if format.answered_in_json(&json!({ "deleted": notice })) {
                return Ok(());
            }
            println!("Borrador {} borrado.", sanitise::plain(&notice));
        }
        LegalNoticesCommand::Recipients { notice } => {
            let answer = client
                .get_answer::<Value>(&format!("{}/recipients", notice_path(&notice)))
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let body = &answer.body;
            recipients_table(array(body, "recipients"))
                .print_or("No hay ningún espacio con plan.".style(theme::muted()));
            println!();
            let to_send = count(body, "toSend");
            match body.get("sendingProblem").and_then(Value::as_str) {
                Some(problem) => println!("{}", sanitise::plain(problem).style(theme::warning())),
                None if to_send == 0 => println!("No queda ningún espacio por avisar."),
                None => println!(
                    "Lo reciben {to_send} espacios. Para mandarlo, fundaia legal-notices send {} --confirm {to_send}, o para que salga a una hora, fundaia legal-notices schedule {} --at \"2027-01-05 09:00\" --confirm {to_send}",
                    sanitise::plain(&notice),
                    sanitise::plain(&notice)
                ),
            }
        }
        LegalNoticesCommand::Preview {
            notice,
            audience,
            html,
        } => {
            let answer = client
                .get_answer::<Value>(&format!(
                    "{}/preview?party={}&language={}&invoices={}",
                    notice_path(&notice),
                    reference(&audience.party),
                    reference(&audience.language),
                    reference(&audience.invoices)
                ))
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            println!(
                "{}",
                sanitise::plain(field(&answer.body, "subject")).style(theme::strong())
            );
            println!();
            println!(
                "{}",
                sanitise::plain(field(&answer.body, if html { "html" } else { "text" }))
            );
        }
        LegalNoticesCommand::Test {
            notice,
            to,
            audience,
        } => {
            let answer = client
                .post_answer::<Value, Value>(
                    &format!("{}/test", notice_path(&notice)),
                    &json!({ "to": to, "party": audience.party, "language": audience.language, "invoices": audience.invoices }),
                )
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            println!(
                "Prueba mandada a {}.",
                sanitise::plain(&to).style(theme::strong())
            );
        }
        LegalNoticesCommand::Send { notice, confirm } => {
            let answer = client
                .post_answer::<Value, Value>(
                    &format!("{}/send", notice_path(&notice)),
                    &json!({ "confirm": confirm }),
                )
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let queued = array(&answer.body, "queued").len();
            println!(
                "Aviso en marcha hacia {queued} espacios. Míralo con fundaia legal-notices show {}",
                sanitise::plain(&notice)
            );
        }
        LegalNoticesCommand::Record {
            notice,
            workspace,
            email,
            sent_at,
            audience,
            accepted,
        } => {
            let answer = client
                .post_answer::<Value, Value>(
                    &format!("{}/deliveries", notice_path(&notice)),
                    &json!({
                        "workspaceId": workspace,
                        "email": email,
                        "sentAt": sent_at,
                        "language": audience.language,
                        "party": audience.party,
                        "invoices": audience.invoices,
                        "acceptedVersion": accepted,
                    }),
                )
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            println!(
                "Apuntado. {} ya tiene este aviso y no se le manda otra vez.",
                sanitise::plain(&workspace).style(theme::strong())
            );
        }
        LegalNoticesCommand::Retry { notice, workspace } => {
            let answer = client
                .post_answer::<Value, Value>(
                    &format!(
                        "{}/deliveries/{}/retry",
                        notice_path(&notice),
                        reference(&workspace)
                    ),
                    &json!({}),
                )
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            println!(
                "Envío a {} de vuelta en la cola.",
                sanitise::plain(&workspace)
            );
        }
        LegalNoticesCommand::Schedule {
            notice,
            at,
            confirm,
        } => {
            let answer = client
                .post_answer::<Value, Value>(
                    &format!("{}/schedule", notice_path(&notice)),
                    &json!({ "at": at, "confirm": confirm }),
                )
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            println!("Programado. {}", scheduled_line(&answer.body));
            println!(
                "Cámbialo con fundaia legal-notices reschedule {} o cancélalo con fundaia legal-notices unschedule {}",
                sanitise::plain(&notice),
                sanitise::plain(&notice)
            );
        }
        LegalNoticesCommand::Reschedule {
            notice,
            at,
            confirm,
        } => {
            let answer = client
                .patch_for::<Value, Value>(
                    &format!("{}/schedule", notice_path(&notice)),
                    &json!({ "at": at, "confirm": confirm }),
                )
                .await?;
            if format.answered_in_json(&answer) {
                return Ok(());
            }
            println!("Hora cambiada. {}", scheduled_line(&answer));
        }
        LegalNoticesCommand::Unschedule { notice } => {
            let answer = client
                .delete_for::<Value>(&format!("{}/schedule", notice_path(&notice)))
                .await?;
            if format.answered_in_json(&answer) {
                return Ok(());
            }
            println!(
                "Envío programado de {} cancelado. No ha salido nada.",
                sanitise::plain(&notice)
            );
        }
        LegalNoticesCommand::Scheduled { all } => {
            let path = if all {
                "/api/infra/platform-sends?kind=legal-notice"
            } else {
                "/api/infra/platform-sends?kind=legal-notice&active=true"
            };
            let answer = client.get_answer::<Value>(path).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            scheduled_table(array(&answer.body, "sends"))
                .print_or("No hay ningún aviso programado.".style(theme::muted()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Harness {
        #[command(subcommand)]
        command: LegalNoticesCommand,
    }

    fn parsed(arguments: &[&str]) -> Result<LegalNoticesCommand, clap::Error> {
        Harness::try_parse_from(std::iter::once("legal-notices").chain(arguments.iter().copied()))
            .map(|harness| harness.command)
    }

    #[test]
    fn it_should_refuse_to_send_without_the_count() {
        assert!(parsed(&["send", "lgn_1"]).is_err());
    }

    #[test]
    fn it_should_read_send_by_its_spanish_name() {
        assert!(matches!(
            parsed(&["mandar", "lgn_1", "--confirm", "3"]),
            Ok(LegalNoticesCommand::Send { confirm: 3, .. })
        ));
    }

    #[test]
    fn it_should_take_a_business_by_default() {
        assert!(matches!(
            parsed(&["preview", "lgn_1"]),
            Ok(LegalNoticesCommand::Preview { audience, .. }) if audience.party == "business"
        ));
    }

    #[test]
    fn it_should_refuse_a_party_it_does_not_know() {
        assert!(parsed(&["preview", "lgn_1", "--party", "otro"]).is_err());
    }

    #[test]
    fn it_should_name_paper_invoices_in_spanish() {
        assert_eq!(invoice_words("paper"), "papel");
    }

    #[test]
    fn it_should_name_a_consumer_in_spanish() {
        assert_eq!(party_words("consumer"), "particular");
    }

    #[test]
    fn it_should_refuse_to_schedule_without_the_count() {
        assert!(parsed(&["schedule", "lgn_1", "--at", "2027-01-05 09:00"]).is_err());
    }

    #[test]
    fn it_should_refuse_to_schedule_without_the_hour() {
        assert!(parsed(&["schedule", "lgn_1", "--confirm", "3"]).is_err());
    }

    #[test]
    fn it_should_read_schedule_by_its_spanish_name() {
        assert!(matches!(
            parsed(&[
                "programar",
                "lgn_1",
                "--at",
                "2027-01-05 09:00",
                "--confirm",
                "3"
            ]),
            Ok(LegalNoticesCommand::Schedule { confirm: 3, .. })
        ));
    }

    #[test]
    fn it_should_keep_the_count_when_a_new_hour_comes_without_one() {
        assert!(matches!(
            parsed(&["reschedule", "lgn_1", "--at", "4h"]),
            Ok(LegalNoticesCommand::Reschedule { confirm: None, .. })
        ));
    }

    #[test]
    fn it_should_read_unschedule_by_its_spanish_name() {
        assert!(matches!(
            parsed(&["desprogramar", "lgn_1"]),
            Ok(LegalNoticesCommand::Unschedule { .. })
        ));
    }

    #[test]
    fn it_should_list_only_the_waiting_sends_by_default() {
        assert!(matches!(
            parsed(&["scheduled"]),
            Ok(LegalNoticesCommand::Scheduled { all: false })
        ));
    }

    #[test]
    fn it_should_name_a_held_send_in_spanish() {
        assert_eq!(send_status_words("held"), "retenido");
    }

    #[test]
    fn it_should_say_when_a_scheduled_notice_goes() {
        assert_eq!(
            scheduled_line(
                &json!({ "scheduled": { "sendAtInMadrid": "el 5 de enero a las 09:00 (hora de Madrid)", "confirmed": 3 } })
            ),
            "Sale el 5 de enero a las 09:00 (hora de Madrid) hacia 3 espacios."
        );
    }

    #[test]
    fn it_should_say_why_a_workspace_is_left_out() {
        assert_eq!(
            left_out_words("already-accepted"),
            "ya aceptó la versión nueva"
        );
    }
}
