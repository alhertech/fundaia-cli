use anyhow::{bail, Context, Result};
use clap::Subcommand;
use futures_util::stream;
use futures_util::stream::StreamExt;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::Variable;
use crate::commands::dotenv;
use crate::commands::flags::{ProtectedEnvFlag, ProtectedFlag};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{truncate, Cell, Table};
use crate::render::{sanitise, theme};

#[derive(Subcommand)]
pub enum VariableCommand {
    /// List them.
    List {
        project: String,
        service: String,

        /// Decrypt the secrets. Each one is recorded on the server.
        #[arg(long)]
        reveal: bool,
    },

    /// Set one.
    Set {
        project: String,
        service: String,
        key: String,
        value: String,

        /// Store it encrypted, and never show it again.
        #[arg(long)]
        secret: bool,

        /// Seal it on the way in, so it is unreadable and unchangeable from the start.
        #[arg(long)]
        sealed: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },

    /// Seal one. The container keeps receiving it, and nobody can read or change it.
    Seal {
        project: String,
        service: String,
        key: String,

        /// The key again. Sealing cannot be undone.
        #[arg(long)]
        confirm: Option<String>,

        #[command(flatten)]
        protected: ProtectedEnvFlag,
    },

    /// Remove one.
    Unset {
        project: String,
        service: String,
        key: String,

        #[command(flatten)]
        protected: ProtectedFlag,
    },

    /// Every `${{ … }}` in a project that will not resolve, with the nearest name that exists.
    Audit { project: String },

    /// Read a `.env` and set every variable in it, in one request.
    Import {
        project: String,
        service: String,

        /// The file to read, or `-` for standard input.
        file: String,

        /// Store them all encrypted.
        #[arg(long)]
        secret: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },
}

pub async fn run(client: &ApiClient, command: VariableCommand, format: Format) -> Result<()> {
    match command {
        VariableCommand::List {
            project,
            service,
            reveal,
        } => variables(client, &project, &service, reveal, format).await,
        VariableCommand::Set {
            project,
            service,
            key,
            value,
            secret,
            sealed,
            protected,
        } => {
            set_variable(
                &protected.applied_to(client),
                &project,
                &service,
                &key,
                &value,
                secret,
                sealed,
            )
            .await
        }
        VariableCommand::Seal {
            project,
            service,
            key,
            confirm,
            protected,
        } => {
            seal_variable(
                &protected.applied_to(client),
                &project,
                &service,
                &key,
                confirm.as_deref(),
            )
            .await
        }
        VariableCommand::Unset {
            project,
            service,
            key,
            protected,
        } => unset_variable(&protected.applied_to(client), &project, &service, &key).await,
        VariableCommand::Audit { project } => audit_variables(client, &project, format).await,
        VariableCommand::Import {
            project,
            service,
            file,
            secret,
            protected,
        } => {
            import_variables(
                &protected.applied_to(client),
                &project,
                &service,
                &file,
                secret,
            )
            .await
        }
    }
}

pub async fn variables(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    reveal: bool,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let page = client.variables_page(&found.id).await?;
    let variables = page.variables;
    let revealed = if reveal {
        revealed_values(client, &variables).await
    } else {
        variables.iter().map(|_| None).collect()
    };

    if format.is_json() {
        let mut entries = Vec::with_capacity(variables.len());
        for (variable, revealed) in variables.iter().zip(revealed) {
            let mut entry = serde_json::to_value(variable)?;
            if let Some(Ok(value)) = revealed {
                entry["value"] = value.into();
            }
            entries.push(entry);
        }
        format.emit(&entries);
        return Ok(());
    }

    let mut table = Table::new(&["clave", "tipo", "valor"]);

    for (variable, revealed) in variables.iter().zip(revealed) {
        let value = match revealed {
            Some(answer) => answer.unwrap_or_else(|_| "no disponible".to_owned()),
            None if variable.is_sealed() => "sellada, solo se puede borrar".to_owned(),
            None => variable
                .preview
                .clone()
                .unwrap_or_else(|| "••••••••".to_owned()),
        };

        let kind = if variable.is_sealed() {
            "sellada".to_owned()
        } else {
            variable.kind.clone()
        };

        table.push(vec![
            Cell::styled(variable.key.clone(), theme::strong()),
            Cell::styled(
                kind,
                match (variable.is_sealed(), variable.kind.as_str()) {
                    (true, _) => theme::warning(),
                    (false, "reference") => theme::accent(),
                    (false, "secret") => theme::warning(),
                    _ => theme::muted(),
                },
            ),
            Cell::plain(truncate(&value, 60)),
        ]);
    }

    table.print_or(format_args!("`{}` no define ninguna variable.", found.name));
    print_notice(page.notice.as_deref());
    Ok(())
}

pub fn print_notice(notice: Option<&str>) {
    if let Some(notice) = notice {
        println!("  {}", sanitise::plain(notice).style(theme::muted()));
    }
}

const REVEALS_AT_ONCE: usize = 8;

async fn revealed_values(
    client: &ApiClient,
    variables: &[Variable],
) -> Vec<Option<Result<String>>> {
    stream::iter(variables)
        .map(|variable| async move {
            if variable.kind == "secret" && !variable.write_only && !variable.is_sealed() {
                Some(client.reveal_variable(&variable.id).await)
            } else {
                None
            }
        })
        .buffered(REVEALS_AT_ONCE)
        .collect()
        .await
}

pub async fn set_variable(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    key: &str,
    value: &str,
    secret: bool,
    sealed: bool,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    client
        .set_variable(&service.id, key, value, secret, sealed)
        .await?;

    println!(
        "  {} {} en {}{}",
        theme::CHECK.style(theme::success()),
        key.style(theme::strong()),
        service.name.style(theme::strong()),
        match (sealed, secret) {
            (true, _) => " (sellada)",
            (false, true) => " (secreto)",
            _ => "",
        },
    );
    if sealed {
        println!(
            "  {}",
            "Su valor ya no se puede leer ni cambiar en ningún sitio. Solo borrarla."
                .style(theme::muted()),
        );
    }
    println!(
        "  {}",
        "Si el servicio está en marcha, se reinicia para recogerla. Dormido, la verá al despertar."
            .style(theme::muted()),
    );

    Ok(())
}

fn unknown_key(service_name: &str, key: &str) -> anyhow::Error {
    Refused::not_found(format!(
        "`{service_name}` no define ninguna variable llamada `{key}`"
    ))
    .into()
}

pub async fn seal_variable(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    key: &str,
    confirmation: Option<&str>,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    let variables = client.variables(&service.id).await?;
    let Some(variable) = variables.into_iter().find(|variable| variable.key == key) else {
        return Err(unknown_key(&service.name, key));
    };

    if variable.is_sealed() {
        println!(
            "  {} {} ya estaba sellada",
            theme::CHECK.style(theme::success()),
            key.style(theme::strong())
        );
        return Ok(());
    }

    if variable.kind == "reference" {
        bail!("`{key}` es una referencia y no guarda ningún valor propio. Sella la variable a la que apunta.");
    }

    if confirmation != Some(key) {
        return Err(Refused::invalid(format!(
            "escribe `--confirm {key}` para sellarla. Dejará de poder verse y de poder cambiarse, y no se deshace"
        ))
        .into());
    }

    client.seal_variable(&variable.id).await?;

    println!(
        "  {} {} sellada en {}",
        theme::CHECK.style(theme::success()),
        key.style(theme::strong()),
        service.name.style(theme::strong()),
    );
    println!(
        "  {}",
        "El contenedor la sigue recibiendo. Nadie más vuelve a verla.".style(theme::muted()),
    );

    Ok(())
}

pub async fn unset_variable(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    key: &str,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    let variables = client.variables(&service.id).await?;
    let Some(variable) = variables.into_iter().find(|variable| variable.key == key) else {
        return Err(unknown_key(&service.name, key));
    };

    client.remove_variable(&variable.id).await?;
    println!(
        "  {} {} eliminada",
        theme::CHECK.style(theme::success()),
        key.style(theme::strong())
    );

    Ok(())
}

pub async fn import_variables(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    file: &str,
    secret: bool,
) -> Result<()> {
    let variables = dotenv::variables_in(&read_text(file)?, secret)?;

    if variables.is_empty() {
        bail!("no hay ninguna variable en {file}");
    }

    let (_, service) = client.locate(project_reference, service_reference).await?;
    let imported = client.import_variables(&service.id, &variables).await?;

    println!(
        "  {} {} en {}{}",
        theme::CHECK.style(theme::success()),
        format!("{imported} variables").style(theme::strong()),
        service.name.style(theme::strong()),
        if secret { " (secretas)" } else { "" },
    );

    for variable in variables.iter().take(5) {
        println!("  {}", variable.key.style(theme::muted()));
    }
    if variables.len() > 5 {
        println!(
            "  {}",
            format!("y {} más", variables.len() - 5).style(theme::muted())
        );
    }

    Ok(())
}

pub fn read_text(file: &str) -> Result<String> {
    if file == "-" {
        return crate::input::everything("el texto");
    }

    std::fs::read_to_string(file).with_context(|| format!("no se ha podido leer {file}"))
}

pub async fn audit_variables(
    client: &ApiClient,
    project_reference: &str,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.variable_audit(&project.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let problems = &answer.body.problems;
    if problems.is_empty() {
        println!(
            "  {} Todas las referencias se resuelven.",
            theme::CHECK.style(theme::success())
        );
        return Ok(());
    }

    let mut table = Table::new(&[
        "variable",
        "servicio",
        "referencia",
        "problema",
        "sugerencia",
    ]);
    for problem in problems {
        table.push(vec![
            Cell::styled(&problem.key, theme::strong()),
            Cell::plain(problem.service.as_deref().unwrap_or("compartida")),
            Cell::plain(truncate(&problem.reference, 50)),
            Cell::styled(problem_word(&problem.kind), theme::danger()),
            Cell::plain(problem.suggestion.as_deref().unwrap_or("")),
        ]);
    }
    table.print();
    Ok(())
}

fn problem_word(kind: &str) -> &str {
    match kind {
        "missing_service" => "no existe el servicio",
        "missing_key" => "no existe la clave",
        other => other,
    }
}
