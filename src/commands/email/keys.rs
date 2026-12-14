use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use super::shared::{confirmed, done, hint, one_named, removed};
use crate::api::client::ApiClient;
use crate::api::models::email::EmailKey;
use crate::commands::environments;
use crate::commands::team::project_for;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

#[derive(Args)]
pub struct KeysArgs {
    #[command(subcommand)]
    command: Option<KeysCommand>,
}

#[derive(Subcommand)]
enum KeysCommand {
    /// Las claves de la API de correo, sin su secreto.
    List,

    /// Crea una clave (fdm_…) y la imprime una sola vez.
    Create {
        /// Para qué es, como producción o la-web.
        #[arg(long, value_name = "NOMBRE")]
        name: String,

        /// Que solo pueda enviar, sin tocar dominios, contactos ni webhooks.
        #[arg(long)]
        sending: bool,

        /// Que solo envíe desde este dominio (su nombre o id); implica --sending.
        #[arg(long, value_name = "DOMINIO")]
        domain: Option<String>,
    },

    /// Revoca una clave, y lo que la use deja de poder enviar al momento.
    Remove {
        /// Su nombre o su id.
        #[arg(value_name = "CLAVE")]
        key: String,

        /// El nombre de la clave, repetido.
        #[arg(long, value_name = "NOMBRE")]
        confirm: Option<String>,
    },
}

fn key_body(name: &str, sending: bool, domain_id: Option<&str>) -> Value {
    let mut body = Map::new();
    body.insert("name".into(), name.trim().into());
    if sending || domain_id.is_some() {
        body.insert("permission".into(), "sending_access".into());
    }
    if let Some(domain_id) = domain_id {
        body.insert("domainId".into(), domain_id.into());
    }
    Value::Object(body)
}

fn permission_word(permission: &str) -> &str {
    match permission {
        "sending_access" => "solo envío",
        "full_access" => "completa",
        other => other,
    }
}

fn connection_body(service_id: &str, environment_id: Option<&str>) -> Value {
    let mut body = Map::new();
    body.insert("serviceId".into(), service_id.into());
    if let Some(environment_id) = environment_id {
        body.insert("environmentId".into(), environment_id.into());
    }
    Value::Object(body)
}

fn key_named(keys: Vec<EmailKey>, reference: &str) -> Result<EmailKey> {
    one_named(
        keys,
        reference,
        |key| vec![key.id.clone(), key.name.clone()],
        "una clave",
    )
}

pub async fn run(
    client: &ApiClient,
    project: Option<&str>,
    args: KeysArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    match args.command {
        None | Some(KeysCommand::List) => {
            let answer = client.email_keys(project_id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let mut table = Table::new(&["clave", "nombre", "permiso", "creada", "último uso"]);
            for key in &answer.body.keys {
                table.push(vec![
                    Cell::styled(key.token_hint.clone(), theme::muted()),
                    Cell::styled(key.name.clone(), theme::strong()),
                    Cell::plain(permission_word(&key.permission)),
                    Cell::styled(time::when(&key.created_at), theme::muted()),
                    Cell::styled(
                        key.last_used_at
                            .as_deref()
                            .map_or_else(|| "nunca".to_owned(), time::when),
                        theme::muted(),
                    ),
                ]);
            }
            table.print_or(
                "  Ninguna clave todavía. Crea una con fundaia email keys create --name <nombre>",
            );
            Ok(())
        }
        Some(KeysCommand::Create {
            name,
            sending,
            domain,
        }) => {
            let domain_id = match domain.as_deref() {
                Some(reference) => Some(
                    client
                        .email_domain(project_id, reference.trim())
                        .await?
                        .body
                        .domain
                        .id,
                ),
                None => None,
            };
            let answer = client
                .create_email_key(project_id, &key_body(&name, sending, domain_id.as_deref()))
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let created = &answer.body;
            done(&format!(
                "clave {} creada ({})",
                sanitise::plain(&created.key.name).style(theme::strong()),
                sanitise::plain(permission_word(&created.key.permission))
            ));
            println!(
                "  {}",
                "Guárdala ahora, porque no se volverá a mostrar.".style(theme::warning())
            );
            println!("  {}", sanitise::plain(&created.token));
            hint("Va en Authorization: Bearer, como FUNDAIA_SEND_API_KEY, o de contraseña SMTP.");
            Ok(())
        }
        Some(KeysCommand::Remove { key, confirm }) => {
            let found = key_named(client.email_keys(project_id).await?.body.keys, &key)?;
            confirmed(
                confirm.as_deref(),
                &[&found.name, &found.id],
                format!(
                    "revocar `{}` deja sin envío a quien la use, al momento. Repite su nombre con --confirm {}",
                    found.name, found.name
                ),
            )?;
            client.remove_email_key(project_id, &found.id).await?;
            removed(
                format,
                &found.id,
                format!("clave {} revocada", sanitise::plain(&found.name)),
            );
            Ok(())
        }
    }
}

pub async fn connect(
    client: &ApiClient,
    project: Option<&str>,
    service: &str,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let found = client.find_service(&project.id, service).await?;
    let environment = match client.environment() {
        Some(reference) => Some(environments::named(
            client.environments(&project.id).await?.body.environments,
            reference,
        )?),
        None => None,
    };
    let answer = client
        .connect_email(
            &project.id,
            &connection_body(
                &found.service_id,
                environment.as_ref().map(|one| one.id.as_str()),
            ),
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let connection = &answer.body;
    done(&format!(
        "{} envía correo con la clave {}",
        sanitise::plain(&found.name).style(theme::strong()),
        sanitise::plain(&connection.key.name)
    ));
    if connection.variables.is_empty() {
        hint("Sus variables ya estaban selladas, así que no se ha cambiado ninguna.");
    } else {
        hint(&format!(
            "Ahora tiene {}. Si está en marcha, se despliega de nuevo con ellas.",
            connection.variables.join(", ")
        ));
    }
    if !connection.revoked_keys.is_empty() {
        hint(&format!(
            "Queda revocada la clave que tenía, {}.",
            connection.revoked_keys.join(", ")
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_ask_for_a_full_key_by_default() {
        assert_eq!(
            key_body("producción", false, None),
            serde_json::json!({ "name": "producción" })
        );
    }

    #[test]
    fn it_should_make_a_key_limited_to_a_domain_a_sending_key() {
        assert_eq!(
            key_body("web", false, Some("edm_1")),
            serde_json::json!({ "name": "web", "permission": "sending_access", "domainId": "edm_1" })
        );
    }

    #[test]
    fn it_should_connect_a_service_in_the_default_environment_unless_told() {
        assert_eq!(
            connection_body("svc_1", None),
            serde_json::json!({ "serviceId": "svc_1" })
        );
    }

    #[test]
    fn it_should_find_a_key_by_its_name() {
        let key: EmailKey = serde_json::from_str(
            r#"{ "id": "emk_1", "name": "Producción", "tokenHint": "fdm_abc…", "permission": "full_access" }"#,
        )
        .unwrap();
        assert_eq!(key_named(vec![key], "producción").unwrap().id, "emk_1");
    }
}
