use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use super::shared::{
    addresses, confirmed, done, hint, insert_list, insert_text, object_of, one_named, pair_of,
    print_body, removed, text_from,
};
use crate::api::client::{Answer, ApiClient};
use crate::api::models::email::{EmailTemplate, EmailTemplateAnswer, TemplateVariable};
use crate::commands::team::project_for;
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

#[derive(Args)]
pub struct TemplatesArgs {
    #[command(subcommand)]
    command: Option<TemplatesCommand>,
}

#[derive(Subcommand)]
enum TemplatesCommand {
    /// Las plantillas del proyecto y si tienen cambios sin publicar.
    List,

    /// Escribe una plantilla; {{nombre}} en el asunto o el cuerpo es una
    /// variable. Se envía con ella cuando se publica.
    Create(TemplateFields),

    /// Una plantilla con su asunto, remitente, variables y texto.
    Show {
        /// Su id, alias o nombre.
        #[arg(value_name = "PLANTILLA")]
        template: String,

        /// Imprime solo el HTML del borrador.
        #[arg(long)]
        html: bool,
    },

    /// Cambia lo que pases del borrador; lo publicado no cambia hasta
    /// `templates publish`.
    Update {
        /// Su id, alias o nombre.
        #[arg(value_name = "PLANTILLA")]
        template: String,

        #[command(flatten)]
        fields: TemplateFields,
    },

    /// Publica el borrador, y lo que se envíe con la plantilla desde ahora lo usa.
    Publish {
        /// Su id, alias o nombre.
        #[arg(value_name = "PLANTILLA")]
        template: String,
    },

    /// Copia una plantilla en otra nueva, sin alias y sin publicar.
    Duplicate {
        /// Su id, alias o nombre.
        #[arg(value_name = "PLANTILLA")]
        template: String,
    },

    /// Rellena el borrador con unas variables y enseña el resultado.
    Preview {
        /// Su id, alias o nombre.
        #[arg(value_name = "PLANTILLA")]
        template: String,

        /// Una variable, como nombre=Ana; repite la opción para cada una.
        #[arg(long = "var", value_name = "CLAVE=VALOR")]
        variables: Vec<String>,

        /// Imprime solo el HTML resultante.
        #[arg(long)]
        html: bool,
    },

    /// Borra una plantilla; lo que se envíe con ella falla desde ese momento.
    Remove {
        /// Su id, alias o nombre.
        #[arg(value_name = "PLANTILLA")]
        template: String,

        /// El nombre de la plantilla, repetido.
        #[arg(long, value_name = "NOMBRE")]
        confirm: Option<String>,
    },
}

#[derive(Args)]
struct TemplateFields {
    /// Su nombre, hasta 120 caracteres.
    #[arg(long, value_name = "NOMBRE")]
    name: Option<String>,

    /// Un alias para enviar con él en vez del id, con minúsculas, números, - y _.
    #[arg(long, value_name = "ALIAS")]
    alias: Option<String>,

    /// El asunto; admite {{variables}}.
    #[arg(long, value_name = "ASUNTO")]
    subject: Option<String>,

    /// El remitente por defecto de lo que se envíe con ella.
    #[arg(long, value_name = "REMITENTE")]
    from: Option<String>,

    /// A quién se responde; repite la opción para varios.
    #[arg(long = "reply-to", value_name = "DIRECCIÓN")]
    reply_to: Vec<String>,

    /// El cuerpo en HTML.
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

    /// El valor de una variable cuando no se da al enviar, como nombre=cliente;
    /// repite la opción para cada una.
    #[arg(long = "fallback", value_name = "CLAVE=VALOR")]
    fallbacks: Vec<String>,
}

fn with_fallbacks(
    current: &[TemplateVariable],
    fallbacks: &[(String, String)],
) -> Vec<TemplateVariable> {
    let mut variables = current.to_vec();
    for (key, fallback) in fallbacks {
        match variables.iter_mut().find(|variable| &variable.key == key) {
            Some(variable) => variable.fallback = Some(fallback.clone()),
            None => variables.push(TemplateVariable {
                key: key.clone(),
                kind: "string".to_owned(),
                fallback: Some(fallback.clone()),
            }),
        }
    }
    variables
}

fn template_body(
    fields: &TemplateFields,
    html: Option<&str>,
    text: Option<&str>,
    variables: Option<&[TemplateVariable]>,
) -> Value {
    let mut body = Map::new();
    insert_text(&mut body, "name", fields.name.as_deref());
    insert_text(&mut body, "alias", fields.alias.as_deref());
    insert_text(&mut body, "subject", fields.subject.as_deref());
    insert_text(&mut body, "from", fields.from.as_deref());
    insert_list(&mut body, "replyTo", &fields.reply_to);
    insert_text(&mut body, "html", html);
    insert_text(&mut body, "text", text);
    if let Some(variables) = variables {
        body.insert(
            "variables".into(),
            serde_json::to_value(variables).unwrap_or_default(),
        );
    }
    Value::Object(body)
}

fn fallbacks_of(fields: &TemplateFields) -> Result<Vec<(String, String)>> {
    fields
        .fallbacks
        .iter()
        .map(|given| pair_of(given, "una variable"))
        .collect()
}

fn template_named(templates: Vec<EmailTemplate>, reference: &str) -> Result<EmailTemplate> {
    one_named(
        templates,
        reference,
        |template| {
            let mut keys = vec![template.id.clone(), template.name.clone()];
            keys.extend(template.alias.clone());
            keys
        },
        "una plantilla",
    )
}

async fn template_for(
    client: &ApiClient,
    project_id: &str,
    reference: &str,
) -> Result<EmailTemplate> {
    template_named(
        client.email_templates(project_id).await?.body.templates,
        reference,
    )
}

fn publication_word(template: &EmailTemplate) -> String {
    match (template.published, template.has_unpublished_changes) {
        (false, _) => "sin publicar".style(theme::warning()).to_string(),
        (true, true) => "con cambios sin publicar"
            .style(theme::warning())
            .to_string(),
        (true, false) => "publicada".style(theme::success()).to_string(),
    }
}

fn variables_line(variables: &[TemplateVariable]) -> String {
    variables
        .iter()
        .map(|variable| match variable.fallback.as_deref() {
            Some(fallback) => format!("{}={}", variable.key, fallback),
            None => variable.key.clone(),
        })
        .map(|word| sanitise::plain(&word))
        .collect::<Vec<_>>()
        .join(", ")
}

fn template_line(template: &EmailTemplate) -> String {
    let alias = template
        .alias
        .as_deref()
        .map(|alias| format!(" ({alias})"))
        .unwrap_or_default();
    format!(
        "{}{}, {}",
        sanitise::plain(&template.name).style(theme::strong()),
        sanitise::plain(&alias).style(theme::muted()),
        publication_word(template)
    )
}

fn print_template(template: &EmailTemplate) {
    println!();
    println!("  {}", template_line(template));
    println!("  {}", template.id.style(theme::muted()));
    println!();
    for (label, value) in [
        ("asunto", sanitise::plain(&template.subject)),
        (
            "de",
            sanitise::plain(template.from.as_deref().unwrap_or_default()),
        ),
        ("responder", addresses(&template.reply_to)),
        ("variables", variables_line(&template.variables)),
        ("cambiada", time::when(&template.updated_at)),
    ] {
        if !value.is_empty() {
            println!("  {:<10} {value}", label.style(theme::muted()));
        }
    }
    println!();
    match template
        .text
        .as_deref()
        .filter(|text| !text.trim().is_empty())
    {
        Some(text) => print_body(text),
        None => hint(&format!(
            "Solo tiene HTML. Míralo con fundaia email templates show {} --html",
            template.id
        )),
    }
}

fn report(format: Format, answer: &Answer<EmailTemplateAnswer>) {
    if !format.answered_in_json(&answer.raw) {
        done(&template_line(&answer.body.template));
    }
}

pub async fn run(
    client: &ApiClient,
    project: Option<&str>,
    args: TemplatesArgs,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let project_id = project.id.as_str();
    match args.command {
        None | Some(TemplatesCommand::List) => {
            let answer = client.email_templates(project_id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let mut table = Table::new(&["plantilla", "alias", "estado", "asunto", "cambiada"]);
            for template in &answer.body.templates {
                table.push(vec![
                    Cell::styled(template.name.clone(), theme::strong()),
                    Cell::styled(template.alias.clone().unwrap_or_default(), theme::muted()),
                    Cell::drawn(publication_word(template)),
                    Cell::plain(template.subject.clone()),
                    Cell::styled(time::when(&template.updated_at), theme::muted()),
                ]);
            }
            table.print_or(
                "  Ninguna plantilla todavía. Crea una con fundaia email templates create --name …",
            );
            Ok(())
        }
        Some(TemplatesCommand::Create(fields)) => {
            let html = text_from(fields.html.as_deref(), fields.html_file.as_deref())?;
            let text = text_from(fields.text.as_deref(), fields.text_file.as_deref())?;
            let fallbacks = fallbacks_of(&fields)?;
            let variables = (!fallbacks.is_empty()).then(|| with_fallbacks(&[], &fallbacks));
            let body = template_body(
                &fields,
                html.as_deref(),
                text.as_deref(),
                variables.as_deref(),
            );
            let answer = client.create_email_template(project_id, &body).await?;
            let id = answer.body.template.id.clone();
            report(format, &answer);
            if !format.is_json() {
                hint(&format!("fundaia email templates publish {id}"));
            }
            Ok(())
        }
        Some(TemplatesCommand::Show { template, html }) => {
            let found = template_for(client, project_id, &template).await?;
            let answer = client.email_template(project_id, &found.id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            if html {
                println!("{}", sanitise::plain(&answer.body.template.html));
                return Ok(());
            }
            print_template(&answer.body.template);
            Ok(())
        }
        Some(TemplatesCommand::Update { template, fields }) => {
            let html = text_from(fields.html.as_deref(), fields.html_file.as_deref())?;
            let text = text_from(fields.text.as_deref(), fields.text_file.as_deref())?;
            let fallbacks = fallbacks_of(&fields)?;
            let found = template_for(client, project_id, &template).await?;
            let variables =
                (!fallbacks.is_empty()).then(|| with_fallbacks(&found.variables, &fallbacks));
            let body = template_body(
                &fields,
                html.as_deref(),
                text.as_deref(),
                variables.as_deref(),
            );
            if body.as_object().is_none_or(Map::is_empty) {
                return Err(Refused::invalid(
                    "nada que cambiar. Usa --name, --alias, --subject, --from, --reply-to, --html, --text o --fallback",
                )
                .into());
            }
            let answer = client
                .change_email_template(project_id, &found.id, &body)
                .await?;
            report(format, &answer);
            Ok(())
        }
        Some(TemplatesCommand::Publish { template }) => {
            let found = template_for(client, project_id, &template).await?;
            let answer = client.publish_email_template(project_id, &found.id).await?;
            report(format, &answer);
            Ok(())
        }
        Some(TemplatesCommand::Duplicate { template }) => {
            let found = template_for(client, project_id, &template).await?;
            let answer = client
                .duplicate_email_template(project_id, &found.id)
                .await?;
            report(format, &answer);
            Ok(())
        }
        Some(TemplatesCommand::Preview {
            template,
            variables,
            html,
        }) => {
            let values = Value::Object(object_of(&variables, "una variable")?);
            let found = template_for(client, project_id, &template).await?;
            let answer = client
                .preview_email_template(project_id, &found.id, &values)
                .await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let preview = &answer.body;
            if html {
                println!("{}", sanitise::plain(&preview.html));
                return Ok(());
            }
            println!();
            println!(
                "  {:<7} {}",
                "asunto".style(theme::muted()),
                sanitise::plain(&preview.subject).style(theme::strong())
            );
            println!();
            print_body(
                preview
                    .text
                    .as_deref()
                    .filter(|text| !text.trim().is_empty())
                    .unwrap_or(&preview.html),
            );
            Ok(())
        }
        Some(TemplatesCommand::Remove { template, confirm }) => {
            let found = template_for(client, project_id, &template).await?;
            let mut accepted = vec![found.name.as_str(), found.id.as_str()];
            accepted.extend(found.alias.as_deref());
            confirmed(
                confirm.as_deref(),
                &accepted,
                format!(
                    "borrar `{}` hace fallar lo que se envíe con ella. Repite su nombre con --confirm {}",
                    found.name,
                    found.alias.as_deref().unwrap_or(&found.name)
                ),
            )?;
            client.remove_email_template(project_id, &found.id).await?;
            removed(
                format,
                &found.id,
                format!("plantilla {} borrada", sanitise::plain(&found.name)),
            );
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn variable(key: &str, fallback: Option<&str>) -> TemplateVariable {
        TemplateVariable {
            key: key.to_owned(),
            kind: "string".to_owned(),
            fallback: fallback.map(str::to_owned),
        }
    }

    #[test]
    fn it_should_give_a_known_variable_its_fallback() {
        let merged = with_fallbacks(
            &[variable("nombre", None), variable("pedido", None)],
            &[("nombre".to_owned(), "cliente".to_owned())],
        );
        assert_eq!(variables_line(&merged), "nombre=cliente, pedido");
    }

    #[test]
    fn it_should_declare_a_variable_it_did_not_know() {
        let merged = with_fallbacks(&[], &[("tienda".to_owned(), "Fundaia".to_owned())]);
        assert_eq!(merged[0].kind, "string");
    }

    #[test]
    fn it_should_find_a_template_by_its_alias() {
        let template: EmailTemplate = serde_json::from_str(
            r#"{ "id": "emt_1", "name": "Bienvenida", "alias": "bienvenida-v2", "subject": "Hola {{nombre}}",
                 "html": "<p>Hola</p>", "variables": [{ "key": "nombre", "type": "string", "fallback": null }],
                 "published": true, "hasUnpublishedChanges": false }"#,
        )
        .unwrap();
        assert_eq!(
            template_named(vec![template], "bienvenida-v2").unwrap().id,
            "emt_1"
        );
    }

    #[test]
    fn it_should_say_a_template_has_changes_left_to_publish() {
        let template: EmailTemplate = serde_json::from_str(
            r#"{ "id": "emt_1", "name": "Bienvenida", "published": true, "hasUnpublishedChanges": true }"#,
        )
        .unwrap();
        assert_eq!(
            theme::silenced(|| publication_word(&template)),
            "con cambios sin publicar"
        );
    }
}
