use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use super::shared::{confirmed, done, hint, insert_text, object_of, one_named, removed};
use crate::api::client::{ApiClient, EmailPage};
use crate::api::models::email::{ContactImport, EmailAudience, EmailContact};
use crate::commands::analytics::grouped;
use crate::commands::team::project_for;
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

const DEFAULT_CONTACTS: u32 = 100;

#[derive(Args)]
pub struct AudiencesArgs {
    #[command(subcommand)]
    command: Option<AudiencesCommand>,
}

#[derive(Subcommand)]
enum AudiencesCommand {
    /// Las audiencias del proyecto, con cuántos contactos y suscritos tienen.
    List,

    /// Crea una audiencia, es decir, una lista de contactos a la que mandar difusiones.
    Create {
        #[arg(value_name = "NOMBRE")]
        name: String,
    },

    /// Le cambia el nombre a una audiencia.
    Rename {
        /// Su nombre o su id.
        #[arg(value_name = "AUDIENCIA")]
        audience: String,

        /// El nombre nuevo.
        #[arg(value_name = "NOMBRE")]
        name: String,
    },

    /// Borra una audiencia con todos sus contactos.
    Remove {
        /// Su nombre o su id.
        #[arg(value_name = "AUDIENCIA")]
        audience: String,

        /// El nombre de la audiencia, repetido.
        #[arg(long, value_name = "NOMBRE")]
        confirm: Option<String>,
    },
}

#[derive(Args)]
pub struct ContactsArgs {
    /// La audiencia, por su nombre o su id.
    #[arg(value_name = "AUDIENCIA")]
    audience: String,

    #[command(subcommand)]
    command: Option<ContactsCommand>,
}

#[derive(Subcommand)]
enum ContactsCommand {
    /// Los contactos de la audiencia.
    List {
        /// Parte de la dirección o del nombre.
        #[arg(long, value_name = "PALABRAS")]
        search: Option<String>,

        /// Cuántos saltarse desde el principio, para ver la página siguiente.
        #[arg(long, value_name = "N")]
        offset: Option<u32>,

        /// Cuántos, como mucho (100 si no dices).
        #[arg(long, value_name = "N")]
        limit: Option<u32>,
    },

    /// Añade un contacto; una dirección que ya está en la audiencia sale con
    /// exit 7.
    Add(ContactAddArgs),

    /// Cambia lo que pases de un contacto y deja el resto como está.
    Update(ContactUpdateArgs),

    /// Borra un contacto de la audiencia.
    Remove {
        /// Su dirección o su id.
        #[arg(value_name = "CONTACTO")]
        contact: String,

        /// La dirección del contacto, repetida.
        #[arg(long, value_name = "DIRECCIÓN")]
        confirm: Option<String>,
    },

    /// Importa un CSV con una columna email (o correo) y, si están, first_name
    /// (nombre), last_name (apellidos) y unsubscribed (baja); sin cabecera, en
    /// ese orden. Crea los nuevos y pone al día el nombre de los que ya estaban.
    Import {
        #[arg(value_name = "ARCHIVO.csv")]
        file: PathBuf,
    },
}

#[derive(Args)]
struct ContactAddArgs {
    #[arg(value_name = "DIRECCIÓN")]
    email: String,

    /// Su nombre, para {{{FIRST_NAME}}} en las difusiones.
    #[arg(long = "first-name", value_name = "NOMBRE")]
    first_name: Option<String>,

    /// Sus apellidos.
    #[arg(long = "last-name", value_name = "APELLIDOS")]
    last_name: Option<String>,

    /// Añádelo dado de baja. Está en la audiencia, pero no recibe difusiones.
    #[arg(long)]
    unsubscribed: bool,

    /// Una propiedad más, como plan=pro; repite la opción para varias.
    #[arg(long = "property", value_name = "CLAVE=VALOR")]
    properties: Vec<String>,
}

#[derive(Args)]
struct ContactUpdateArgs {
    /// Su dirección o su id.
    #[arg(value_name = "CONTACTO")]
    contact: String,

    /// Su dirección nueva.
    #[arg(long, value_name = "DIRECCIÓN")]
    email: Option<String>,

    /// Su nombre; '' lo borra.
    #[arg(long = "first-name", value_name = "NOMBRE")]
    first_name: Option<String>,

    /// Sus apellidos; '' los borra.
    #[arg(long = "last-name", value_name = "APELLIDOS")]
    last_name: Option<String>,

    /// Dalo de baja de las difusiones.
    #[arg(long, conflicts_with = "subscribed")]
    unsubscribed: bool,

    /// Vuelve a darlo de alta.
    #[arg(long)]
    subscribed: bool,

    /// Sus propiedades, todas, que sustituyen a las que tiene.
    #[arg(long = "property", value_name = "CLAVE=VALOR")]
    properties: Vec<String>,
}

fn contact_add_body(args: &ContactAddArgs) -> Result<Value> {
    let mut body = Map::new();
    body.insert("email".into(), args.email.trim().into());
    insert_text(&mut body, "firstName", args.first_name.as_deref());
    insert_text(&mut body, "lastName", args.last_name.as_deref());
    if args.unsubscribed {
        body.insert("unsubscribed".into(), true.into());
    }
    if !args.properties.is_empty() {
        body.insert(
            "properties".into(),
            Value::Object(object_of(&args.properties, "una propiedad")?),
        );
    }
    Ok(Value::Object(body))
}

fn contact_update_body(args: &ContactUpdateArgs) -> Result<Value> {
    let mut body = Map::new();
    insert_text(&mut body, "email", args.email.as_deref().map(str::trim));
    insert_text(&mut body, "firstName", args.first_name.as_deref());
    insert_text(&mut body, "lastName", args.last_name.as_deref());
    if args.unsubscribed || args.subscribed {
        body.insert("unsubscribed".into(), args.unsubscribed.into());
    }
    if !args.properties.is_empty() {
        body.insert(
            "properties".into(),
            Value::Object(object_of(&args.properties, "una propiedad")?),
        );
    }
    Ok(Value::Object(body))
}

fn audience_named(audiences: Vec<EmailAudience>, reference: &str) -> Result<EmailAudience> {
    one_named(
        audiences,
        reference,
        |audience| vec![audience.id.clone(), audience.name.clone()],
        "una audiencia",
    )
}

pub(super) async fn audience_for(
    client: &ApiClient,
    project_id: &str,
    reference: &str,
) -> Result<EmailAudience> {
    audience_named(
        client.email_audiences(project_id).await?.body.audiences,
        reference,
    )
}

fn contact_name(contact: &EmailContact) -> String {
    [contact.first_name.as_deref(), contact.last_name.as_deref()]
        .into_iter()
        .flatten()
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn import_lines(result: &ContactImport) -> Vec<String> {
    let mut lines = vec![format!(
        "{} nuevos, {} actualizados, {} sin importar",
        grouped(result.created),
        grouped(result.updated),
        result.skipped.len()
    )];
    lines.extend(
        result
            .skipped
            .iter()
            .map(|line| format!("línea {}: {}", line.line, sanitise::plain(&line.reason))),
    );
    lines
}

pub async fn audiences(
    client: &ApiClient,
    project: Option<&str>,
    args: AudiencesArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    match args.command {
        None | Some(AudiencesCommand::List) => {
            let answer = client.email_audiences(project_id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let mut table = Table::new(&["audiencia", "contactos", "suscritos", "creada"]);
            for audience in &answer.body.audiences {
                table.push(vec![
                    Cell::styled(audience.name.clone(), theme::strong()),
                    Cell::plain(grouped(audience.contacts)),
                    Cell::plain(grouped(audience.subscribed)),
                    Cell::styled(time::when(&audience.created_at), theme::muted()),
                ]);
            }
            table.print_or(
                "  Ninguna audiencia todavía. Crea una con fundaia email audiences create <nombre>",
            );
            Ok(())
        }
        Some(AudiencesCommand::Create { name }) => {
            let answer = client
                .create_email_audience(project_id, name.trim())
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let audience = &answer.body.audience;
            done(&format!(
                "audiencia {} creada ({})",
                sanitise::plain(&audience.name).style(theme::strong()),
                audience.id.style(theme::muted())
            ));
            hint(&format!(
                "fundaia email contacts {} add <dirección>",
                audience.id
            ));
            Ok(())
        }
        Some(AudiencesCommand::Rename { audience, name }) => {
            let found = audience_for(client, project_id, &audience).await?;
            let answer = client
                .rename_email_audience(project_id, &found.id, name.trim())
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&format!(
                "ahora se llama {}",
                sanitise::plain(&answer.body.audience.name).style(theme::strong())
            ));
            Ok(())
        }
        Some(AudiencesCommand::Remove { audience, confirm }) => {
            let found = audience_for(client, project_id, &audience).await?;
            confirmed(
                confirm.as_deref(),
                &[&found.name, &found.id],
                format!(
                    "borrar `{}` se lleva sus {} contactos y no se deshace. Repite su nombre con --confirm {}",
                    found.name, found.contacts, found.name
                ),
            )?;
            client.remove_email_audience(project_id, &found.id).await?;
            removed(
                format,
                &found.id,
                format!("audiencia {} borrada", sanitise::plain(&found.name)),
            );
            Ok(())
        }
    }
}

pub async fn contacts(
    client: &ApiClient,
    project: Option<&str>,
    args: ContactsArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    let audience = audience_for(client, project_id, &args.audience).await?;
    match args.command {
        None => list(client, project_id, &audience, &EmailPage::default(), format).await,
        Some(ContactsCommand::List {
            search,
            offset,
            limit,
        }) => {
            let page = EmailPage {
                search: search.as_deref(),
                offset,
                limit,
                ..EmailPage::default()
            };
            list(client, project_id, &audience, &page, format).await
        }
        Some(ContactsCommand::Add(add)) => {
            let answer = client
                .add_email_contact(project_id, &audience.id, &contact_add_body(&add)?)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            done(&format!(
                "{} está en {}",
                sanitise::plain(&answer.body.contact.email).style(theme::strong()),
                sanitise::plain(&audience.name)
            ));
            Ok(())
        }
        Some(ContactsCommand::Update(update)) => {
            let body = contact_update_body(&update)?;
            if body.as_object().is_none_or(Map::is_empty) {
                return Err(Refused::invalid(
                    "nada que cambiar. Usa --email, --first-name, --last-name, --unsubscribed, --subscribed o --property",
                )
                .into());
            }
            let answer = client
                .change_email_contact(project_id, &audience.id, update.contact.trim(), &body)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let contact = &answer.body.contact;
            done(&format!(
                "{} {}",
                sanitise::plain(&contact.email).style(theme::strong()),
                if contact.unsubscribed {
                    "(dado de baja)"
                } else {
                    "(suscrito)"
                }
                .style(theme::muted())
            ));
            Ok(())
        }
        Some(ContactsCommand::Remove { contact, confirm }) => {
            let reference = contact.trim();
            let typed = confirm.as_deref().map(str::trim);
            confirmed(
                typed,
                &[reference],
                format!(
                    "borrar a `{reference}` de {} no se deshace. Repítelo con --confirm {reference}",
                    audience.name
                ),
            )?;
            client
                .remove_email_contact(project_id, &audience.id, reference)
                .await?;
            removed(
                format,
                reference,
                format!(
                    "{} ya no está en {}",
                    sanitise::plain(reference),
                    sanitise::plain(&audience.name)
                ),
            );
            Ok(())
        }
        Some(ContactsCommand::Import { file }) => {
            let csv = std::fs::read_to_string(&file)
                .with_context(|| format!("no se pudo leer {}", file.display()))?;
            let answer = client
                .import_email_contacts(project_id, &audience.id, &csv)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let mut lines = import_lines(&answer.body).into_iter();
            if let Some(summary) = lines.next() {
                done(&summary);
            }
            for line in lines {
                println!("    {}", line.style(theme::warning()));
            }
            Ok(())
        }
    }
}

async fn list(
    client: &ApiClient,
    project_id: &str,
    audience: &EmailAudience,
    page: &EmailPage<'_>,
    format: Format,
) -> Result<()> {
    let answer = client
        .email_contacts(project_id, &audience.id, page)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let mut table = Table::new(&["contacto", "nombre", "", "desde"]);
    for contact in &answer.body.contacts {
        table.push(vec![
            Cell::styled(contact.email.clone(), theme::strong()),
            Cell::plain(contact_name(contact)),
            if contact.unsubscribed {
                Cell::styled("de baja", theme::warning())
            } else {
                Cell::styled("suscrito", theme::muted())
            },
            Cell::styled(time::when(&contact.created_at), theme::muted()),
        ]);
    }
    table.print_or(format_args!(
        "  {} no tiene contactos. Añade uno con fundaia email contacts {} add <dirección>",
        sanitise::plain(&audience.name),
        audience.id
    ));
    let shown = u32::try_from(answer.body.contacts.len()).unwrap_or(u32::MAX);
    if shown > 0 && shown == page.limit.unwrap_or(DEFAULT_CONTACTS) {
        hint(&format!(
            "Los siguientes se ven con fundaia email contacts {} list --offset {}",
            audience.id,
            page.offset.unwrap_or(0) + shown
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_add_a_contact_with_only_what_was_given() {
        let args = ContactAddArgs {
            email: " ana@example.org ".to_owned(),
            first_name: Some("Ana".to_owned()),
            last_name: None,
            unsubscribed: false,
            properties: Vec::new(),
        };
        assert_eq!(
            contact_add_body(&args).unwrap(),
            serde_json::json!({ "email": "ana@example.org", "firstName": "Ana" })
        );
    }

    #[test]
    fn it_should_subscribe_a_contact_again() {
        let args = ContactUpdateArgs {
            contact: "ana@example.org".to_owned(),
            email: None,
            first_name: None,
            last_name: None,
            unsubscribed: false,
            subscribed: true,
            properties: vec!["plan=pro".to_owned()],
        };
        assert_eq!(
            contact_update_body(&args).unwrap(),
            serde_json::json!({ "unsubscribed": false, "properties": { "plan": "pro" } })
        );
    }

    #[test]
    fn it_should_say_which_lines_of_an_import_were_skipped() {
        let result: ContactImport = serde_json::from_str(
            r#"{ "created": 1200, "updated": 3, "skipped": [{ "line": 7, "reason": "La dirección no es válida" }] }"#,
        )
        .unwrap();
        assert_eq!(
            import_lines(&result),
            [
                "1200 nuevos, 3 actualizados, 1 sin importar",
                "línea 7: La dirección no es válida"
            ]
        );
    }

    #[test]
    fn it_should_name_a_contact_by_first_and_last_name() {
        let contact: EmailContact = serde_json::from_str(
            r#"{ "id": "ect_1", "email": "ana@example.org", "firstName": "Ana", "lastName": "Ruiz" }"#,
        )
        .unwrap();
        assert_eq!(contact_name(&contact), "Ana Ruiz");
    }
}
