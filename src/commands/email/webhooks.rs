use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use super::shared::{confirmed, done, hint, insert_list, insert_text, one_named, removed};
use crate::api::client::ApiClient;
use crate::api::models::email::{EmailWebhook, EmailWebhookDelivery};
use crate::commands::team::project_for;
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{truncate, Cell, Table};
use crate::render::{sanitise, theme, time};

#[derive(Args)]
pub struct WebhooksArgs {
    #[command(subcommand)]
    command: Option<WebhooksCommand>,
}

#[derive(Subcommand)]
enum WebhooksCommand {
    /// Los webhooks del correo y los eventos que se pueden pedir.
    List,

    /// Añade un webhook firmado; el secreto se imprime una sola vez.
    Add {
        /// La dirección https que recibe los eventos.
        #[arg(long, value_name = "URL")]
        endpoint: String,

        /// Un evento, como email.delivered o email.bounced; repite la opción o
        /// sepáralos con comas. Todos si no dices ninguno.
        #[arg(long = "event", value_name = "EVENTO", value_delimiter = ',')]
        events: Vec<String>,
    },

    /// Cambia la dirección o los eventos, o lo pausa y lo reanuda.
    Update {
        /// Su id o su dirección.
        #[arg(value_name = "WEBHOOK")]
        webhook: String,

        /// La dirección nueva.
        #[arg(long, value_name = "URL")]
        endpoint: Option<String>,

        /// Sus eventos, todos, que sustituyen a los que tiene.
        #[arg(long = "event", value_name = "EVENTO", value_delimiter = ',')]
        events: Vec<String>,

        /// Vuelve a enviarle eventos.
        #[arg(long, conflicts_with = "disable")]
        enable: bool,

        /// Deja de enviarle eventos sin borrarlo.
        #[arg(long)]
        disable: bool,
    },

    /// Borra un webhook y su secreto.
    Remove {
        /// Su id o su dirección.
        #[arg(value_name = "WEBHOOK")]
        webhook: String,

        /// Su id o su dirección, repetido.
        #[arg(long, value_name = "WEBHOOK")]
        confirm: Option<String>,
    },

    /// Le manda un evento de prueba; mira cómo fue con `webhooks deliveries`.
    Test {
        /// Su id o su dirección.
        #[arg(value_name = "WEBHOOK")]
        webhook: String,
    },

    /// Los últimos envíos a un webhook, con su evento, estado, intentos y error.
    Deliveries {
        /// Su id o su dirección.
        #[arg(value_name = "WEBHOOK")]
        webhook: String,

        /// Cuántos, como mucho (hasta 200).
        #[arg(long, value_name = "N")]
        limit: Option<u32>,
    },

    /// Vuelve a mandar un envío que falló.
    Retry {
        /// Su id o su dirección.
        #[arg(value_name = "WEBHOOK")]
        webhook: String,

        /// El envío, por su id.
        #[arg(value_name = "ENVÍO")]
        delivery: String,
    },
}

fn webhook_body(endpoint: Option<&str>, events: &[String], enabled: Option<bool>) -> Value {
    let mut body = Map::new();
    insert_text(&mut body, "endpoint", endpoint.map(str::trim));
    let events: Vec<String> = events
        .iter()
        .map(|event| event.trim().to_owned())
        .filter(|event| !event.is_empty())
        .collect();
    insert_list(&mut body, "events", &events);
    if let Some(enabled) = enabled {
        body.insert("enabled".into(), enabled.into());
    }
    Value::Object(body)
}

fn webhook_named(webhooks: Vec<EmailWebhook>, reference: &str) -> Result<EmailWebhook> {
    one_named(
        webhooks,
        reference,
        |webhook| vec![webhook.id.clone(), webhook.endpoint.clone()],
        "un webhook",
    )
}

async fn webhook_for(
    client: &ApiClient,
    project_id: &str,
    reference: &str,
) -> Result<EmailWebhook> {
    webhook_named(
        client.email_webhooks(project_id).await?.body.webhooks,
        reference,
    )
}

fn events_words(webhook: &EmailWebhook, known: usize) -> String {
    if known > 0 && webhook.events.len() >= known {
        "todos".to_owned()
    } else {
        webhook.events.join(", ")
    }
}

fn delivery_status_word(status: &str) -> &str {
    match status {
        "pending" => "pendiente",
        "delivered" => "entregado",
        "failed" => "falló",
        other => other,
    }
}

fn delivery_row(delivery: &EmailWebhookDelivery) -> Vec<Cell> {
    let style = match delivery.status.as_str() {
        "delivered" => theme::success(),
        "failed" => theme::danger(),
        _ => theme::warning(),
    };
    let answer = match (delivery.last_status, delivery.last_error.as_deref()) {
        (_, Some(error)) if !error.is_empty() => error.to_owned(),
        (Some(status), _) => status.to_string(),
        _ => String::new(),
    };
    vec![
        Cell::styled(delivery.id.clone(), theme::muted()),
        Cell::plain(delivery.event_type.clone()),
        Cell::styled(delivery_status_word(&delivery.status), style),
        Cell::plain(delivery.attempts.to_string()),
        Cell::styled(truncate(&answer, 60), theme::muted()),
        Cell::styled(time::when(&delivery.created_at), theme::muted()),
    ]
}

pub async fn run(
    client: &ApiClient,
    project: Option<&str>,
    args: WebhooksArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    match args.command {
        None | Some(WebhooksCommand::List) => {
            let answer = client.email_webhooks(project_id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let page = &answer.body;
            let mut table = Table::new(&["webhook", "dirección", "eventos", ""]);
            for webhook in &page.webhooks {
                table.push(vec![
                    Cell::styled(webhook.id.clone(), theme::muted()),
                    Cell::styled(
                        webhook.endpoint.clone(),
                        if webhook.enabled {
                            theme::strong()
                        } else {
                            theme::muted()
                        },
                    ),
                    Cell::plain(events_words(webhook, page.events.len())),
                    if webhook.enabled {
                        Cell::plain("")
                    } else {
                        Cell::styled("en pausa", theme::warning())
                    },
                ]);
            }
            table.print_or(
                "  Ningún webhook todavía. Añade uno con fundaia email webhooks add --endpoint https://…",
            );
            if !page.events.is_empty() {
                println!();
                hint(&sanitise::plain(&format!(
                    "Los eventos posibles son {}",
                    page.events.join(", ")
                )));
            }
            Ok(())
        }
        Some(WebhooksCommand::Add { endpoint, events }) => {
            let answer = client
                .create_email_webhook(project_id, &webhook_body(Some(&endpoint), &events, None))
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let created = &answer.body;
            done(&format!(
                "{} recibirá {}",
                sanitise::plain(&created.webhook.endpoint).style(theme::strong()),
                if events.is_empty() {
                    "todos los eventos".to_owned()
                } else {
                    sanitise::plain(&created.webhook.events.join(", "))
                }
            ));
            println!(
                "  {}",
                "Este es el secreto para comprobar la firma (webhook-signature). Cópialo ahora, porque no se volverá a mostrar."
                    .style(theme::warning())
            );
            println!("  {}", sanitise::plain(&created.signing_secret));
            hint(&format!(
                "fundaia email webhooks test {}",
                created.webhook.id
            ));
            Ok(())
        }
        Some(WebhooksCommand::Update {
            webhook,
            endpoint,
            events,
            enable,
            disable,
        }) => {
            let enabled = if enable {
                Some(true)
            } else if disable {
                Some(false)
            } else {
                None
            };
            let body = webhook_body(endpoint.as_deref(), &events, enabled);
            if body.as_object().is_none_or(Map::is_empty) {
                return Err(Refused::invalid(
                    "nada que cambiar. Usa --endpoint, --event, --enable o --disable",
                )
                .into());
            }
            let found = webhook_for(client, project_id, &webhook).await?;
            let answer = client
                .change_email_webhook(project_id, &found.id, &body)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let changed = &answer.body.webhook;
            done(&format!(
                "{} {}",
                sanitise::plain(&changed.endpoint).style(theme::strong()),
                if changed.enabled {
                    sanitise::plain(&format!("recibe {}", changed.events.join(", ")))
                } else {
                    "en pausa".to_owned()
                }
                .style(theme::muted())
            ));
            Ok(())
        }
        Some(WebhooksCommand::Remove { webhook, confirm }) => {
            let found = webhook_for(client, project_id, &webhook).await?;
            confirmed(
                confirm.as_deref(),
                &[&found.id, &found.endpoint],
                format!(
                    "borrar el webhook de {} olvida su secreto. Repite su id con --confirm {}",
                    found.endpoint, found.id
                ),
            )?;
            client.remove_email_webhook(project_id, &found.id).await?;
            removed(
                format,
                &found.id,
                format!("{} ya no recibe eventos", sanitise::plain(&found.endpoint)),
            );
            Ok(())
        }
        Some(WebhooksCommand::Test { webhook }) => {
            let found = webhook_for(client, project_id, &webhook).await?;
            let answer = client.test_email_webhook(project_id, &found.id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&format!(
                "prueba en cola para {}",
                sanitise::plain(&found.endpoint).style(theme::strong())
            ));
            hint(&format!("fundaia email webhooks deliveries {}", found.id));
            Ok(())
        }
        Some(WebhooksCommand::Deliveries { webhook, limit }) => {
            let found = webhook_for(client, project_id, &webhook).await?;
            let answer = client
                .email_webhook_deliveries(project_id, &found.id, limit)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let mut table = Table::new(&[
                "envío",
                "evento",
                "estado",
                "intentos",
                "respuesta",
                "cuándo",
            ]);
            for delivery in &answer.body.deliveries {
                table.push(delivery_row(delivery));
            }
            table.print_or("  Ningún envío todavía.");
            Ok(())
        }
        Some(WebhooksCommand::Retry { webhook, delivery }) => {
            let found = webhook_for(client, project_id, &webhook).await?;
            let answer = client
                .retry_email_delivery(project_id, &found.id, delivery.trim())
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&format!("{} vuelve a la cola", delivery.trim()));
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_leave_the_events_to_the_server_when_none_is_given() {
        assert_eq!(
            webhook_body(Some(" https://hooks.example.org/correo "), &[], None),
            serde_json::json!({ "endpoint": "https://hooks.example.org/correo" })
        );
    }

    #[test]
    fn it_should_pause_a_webhook_without_touching_the_rest() {
        assert_eq!(
            webhook_body(None, &[], Some(false)),
            serde_json::json!({ "enabled": false })
        );
    }

    #[test]
    fn it_should_find_a_webhook_by_its_address() {
        let webhook: EmailWebhook = serde_json::from_str(
            r#"{ "id": "ewh_1", "endpoint": "https://hooks.example.org/correo", "events": ["email.delivered"], "enabled": true }"#,
        )
        .unwrap();
        assert_eq!(
            webhook_named(vec![webhook], "https://hooks.example.org/correo")
                .unwrap()
                .id,
            "ewh_1"
        );
    }

    #[test]
    fn it_should_say_all_when_a_webhook_takes_every_event() {
        let webhook: EmailWebhook = serde_json::from_str(
            r#"{ "id": "ewh_1", "endpoint": "https://x", "events": ["email.sent", "email.delivered"] }"#,
        )
        .unwrap();
        assert_eq!(events_words(&webhook, 2), "todos");
    }
}
