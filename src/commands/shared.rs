use anyhow::Result;
use clap::Subcommand;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::Variable;
use crate::commands::flags::ProtectedFlag;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme};

#[derive(Subcommand)]
pub enum SharedCommand {
    /// Every environment's, and `--env`'s own.
    List { project: String },

    /// Share one. Every environment gets it unless `--env-only`.
    Set {
        project: String,
        key: String,
        value: String,

        /// Store it encrypted, and never show it again.
        #[arg(long)]
        secret: bool,

        /// Only `--env`'s environment (or the default one) gets it.
        #[arg(long = "env-only")]
        env_only: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },

    /// Stop sharing one.
    Unset {
        project: String,
        key: String,

        /// Remove the environment's own, not every environment's.
        #[arg(long = "env-only")]
        env_only: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },
}

pub async fn run(client: &ApiClient, command: SharedCommand, format: Format) -> Result<()> {
    match command {
        SharedCommand::List { project } => list(client, &project, format).await,
        SharedCommand::Set {
            project,
            key,
            value,
            secret,
            env_only,
            protected,
        } => {
            set(
                &protected.applied_to(client),
                SetRequest {
                    project: &project,
                    key: &key,
                    value: &value,
                    secret,
                    environment_only: env_only,
                },
                format,
            )
            .await
        }
        SharedCommand::Unset {
            project,
            key,
            env_only,
            protected,
        } => {
            unset(
                &protected.applied_to(client),
                &project,
                &key,
                env_only,
                format,
            )
            .await
        }
    }
}

pub async fn list(client: &ApiClient, project_reference: &str, format: Format) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.shared_variables(&project.id).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let page = &answer.body;
    let mut table = Table::new(&["variable", "valor", "dónde"]);
    for variable in &page.environment.variables {
        table.push(row(variable, &format!("solo {}", page.environment.name)));
    }
    for variable in &page.project {
        table.push(row(variable, "todos los entornos"));
    }

    table.print_or(format_args!(
        "`{}` no comparte variables. fundaia shared set {} CLAVE valor",
        project.name, project.slug
    ));
    crate::commands::variables::print_notice(page.notice.as_deref());
    Ok(())
}

fn row(variable: &Variable, scope: &str) -> Vec<Cell> {
    vec![
        Cell::styled(sanitise::plain(&variable.key), theme::strong()),
        Cell::styled(
            variable
                .preview
                .as_deref()
                .map_or_else(|| "••••••••".to_owned(), sanitise::plain),
            theme::muted(),
        ),
        Cell::plain(scope.to_owned()),
    ]
}

pub struct SetRequest<'a> {
    pub project: &'a str,
    pub key: &'a str,
    pub value: &'a str,
    pub secret: bool,
    pub environment_only: bool,
}

pub async fn set(client: &ApiClient, request: SetRequest<'_>, format: Format) -> Result<()> {
    let project = client.find_project(request.project).await?;
    let answer = client
        .set_shared_variable(
            &project.id,
            request.key,
            request.value,
            request.secret,
            request.environment_only,
        )
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        request.key.style(theme::strong()),
        if request.environment_only {
            "compartida en este entorno"
        } else {
            "compartida en todos los entornos"
        }
        .style(theme::muted()),
    );
    println!(
        "  {}",
        "Cada servicio la recibe en su siguiente despliegue; una clave propia del servicio gana."
            .style(theme::muted()),
    );
    Ok(())
}

pub async fn unset(
    client: &ApiClient,
    project_reference: &str,
    key: &str,
    environment_only: bool,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client
        .unset_shared_variable(&project.id, key, environment_only)
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!(
        "  {} {} ya no se comparte",
        theme::CHECK.style(theme::success()),
        key.style(theme::strong()),
    );
    Ok(())
}
