use anyhow::{bail, Result};
use clap::Subcommand;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::commands::variables;
use crate::output::Format;
use crate::render::theme;

#[derive(Subcommand)]
pub enum ConfigCommand {
    /// Print it, with where the container reads it.
    Show {
        project: String,
        service: String,

        /// Only the file, so it can be redirected into one.
        #[arg(long)]
        plain: bool,
    },

    /// Replace it. From then on the form never overwrites it again.
    Edit {
        project: String,
        service: String,

        /// The file to send, or `-` for standard input.
        #[arg(long, default_value = "-")]
        file: String,
    },
}

pub async fn run(client: &ApiClient, command: ConfigCommand, format: Format) -> Result<()> {
    match command {
        ConfigCommand::Show {
            project,
            service,
            plain,
        } => service_config(client, &project, &service, plain, format).await,
        ConfigCommand::Edit {
            project,
            service,
            file,
        } => edit_service_config(client, &project, &service, &file).await,
    }
}

pub async fn service_config(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    plain: bool,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let page = client.service_config(&found.id).await?;

    if format.is_json() && !plain {
        format.emit(&page);
        return Ok(());
    }

    if plain {
        print!("{}", page.config.content);
        return Ok(());
    }

    println!();
    println!(
        "  {}  {}",
        page.config.container_path.style(theme::strong()),
        match page.config.source.as_str() {
            "edited" => "editado a mano, así que el formulario ya no lo sobrescribe".to_owned(),
            _ => "generado desde el formulario".to_owned(),
        }
        .style(theme::muted()),
    );

    if !page.stale_targets.is_empty() {
        println!(
            "  {} {} apuntan a un servicio que ya no existe",
            "!".style(theme::warning()),
            page.stale_targets.len(),
        );
    }

    for warning in &page.config.warnings {
        println!("  {} {}", "!".style(theme::warning()), warning);
    }

    println!();
    for line in page.config.content.lines() {
        println!("  {line}");
    }
    println!();
    Ok(())
}

pub async fn edit_service_config(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    file: &str,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let content = variables::read_text(file)?;

    if content.trim().is_empty() {
        bail!("la configuración está vacía");
    }

    client.edit_service_config(&found.id, &content).await?;

    println!(
        "  {} configuración de {}",
        theme::CHECK.style(theme::success()),
        found.name.style(theme::strong()),
    );
    println!(
        "  {}",
        "editada a mano, así que el formulario ya no la sobrescribe".style(theme::muted()),
    );
    Ok(())
}
