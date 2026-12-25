use anyhow::{bail, Result};
use clap::Subcommand;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::commands::{deletion, dns};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::theme;

mod notes;
mod picture;

#[derive(Subcommand)]
pub enum ProjectCommand {
    /// Create one.
    New {
        name: String,

        #[arg(long)]
        description: Option<String>,

        /// Which shared space it belongs to. Yours, if you say nothing.
        #[arg(long)]
        workspace: Option<String>,
    },

    /// Change its name, its description, or both.
    Rename {
        project: String,
        /// The new name. Leave it out to only change the description.
        name: Option<String>,

        #[arg(long)]
        description: Option<String>,
    },

    /// What deleting it would take, without deleting anything.
    ///
    /// Each environment's services with their volumes and the space they use,
    /// their domains and their backups, the volumes no service holds, and
    /// whether variables of other projects still point in, which stops the
    /// deletion.
    Deletion { project: String },

    /// Delete it, with everything under it. There is no archive.
    ///
    /// Without `--confirm` it lists what would go, as `project deletion` does,
    /// and deletes nothing.
    Delete {
        project: String,

        /// The project's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Hand it to another shared space, which is the whole of sharing it.
    Move { project: String, workspace: String },

    /// Star it, so it comes first in your lists, and only in yours.
    Star { project: String },

    /// Take the star away.
    Unstar { project: String },

    /// Its picture. Say which it is, upload one, look for a logo in its repositories, or remove it.
    Picture {
        project: String,

        /// An image to upload, in PNG, JPEG, WebP, GIF, SVG or ICO and up to 512 KB.
        #[arg(long, conflicts_with_all = ["find", "remove"])]
        file: Option<std::path::PathBuf>,

        /// Look for a logo, icon or favicon in the GitHub repositories of its services.
        #[arg(long, conflicts_with = "remove")]
        find: bool,

        /// Take the picture away; its initial is drawn instead.
        #[arg(long)]
        remove: bool,
    },

    /// Its notes, in Markdown. Print them, or replace them from a file (`-` reads stdin).
    Notes {
        project: String,

        /// Replace the notes with this file's text; `-` reads it from stdin.
        #[arg(long, value_name = "FILE", conflicts_with = "clear")]
        set: Option<String>,

        /// Empty the notes.
        #[arg(long)]
        clear: bool,
    },
}

pub async fn run(client: &ApiClient, command: ProjectCommand, format: Format) -> Result<()> {
    match command {
        ProjectCommand::New {
            name,
            description,
            workspace,
        } => create_project(client, &name, description.as_deref(), workspace.as_deref()).await,
        ProjectCommand::Rename {
            project,
            name,
            description,
        } => rename_project(client, &project, name.as_deref(), description.as_deref()).await,
        ProjectCommand::Deletion { project } => deletion::preview(client, &project, format).await,
        ProjectCommand::Delete { project, confirm } => {
            delete_project(client, &project, confirm.as_deref(), format).await
        }
        ProjectCommand::Move { project, workspace } => {
            move_project(client, &project, &workspace).await
        }
        ProjectCommand::Star { project } => favorite_project(client, &project, true, format).await,
        ProjectCommand::Unstar { project } => {
            favorite_project(client, &project, false, format).await
        }
        ProjectCommand::Picture {
            project,
            file,
            find,
            remove,
        } => {
            let change = match (file, find, remove) {
                (Some(path), _, _) => picture::PictureChange::Upload(path),
                (None, true, _) => picture::PictureChange::Find,
                (None, false, true) => picture::PictureChange::Remove,
                (None, false, false) => picture::PictureChange::Show,
            };
            picture::project_picture(client, &project, change, format).await
        }
        ProjectCommand::Notes {
            project,
            set,
            clear,
        } => {
            let change = match (set, clear) {
                (Some(source), _) => notes::NotesChange::Set(source),
                (None, true) => notes::NotesChange::Clear,
                (None, false) => notes::NotesChange::Show,
            };
            notes::project_notes(client, &project, change, format).await
        }
    }
}

pub async fn status(client: &ApiClient, format: Format) -> Result<()> {
    let (projects, version) = tokio::join!(client.projects(), client.version());
    let projects = projects?;
    let version = version.ok();

    if format.is_json() {
        format.emit(&serde_json::json!({
            "url": client.base(),
            "cli": env!("CARGO_PKG_VERSION"),
            "server": version,
            "projects": projects,
        }));
        return Ok(());
    }

    let services: u32 = projects.iter().map(|project| project.service_count).sum();
    let online: u32 = projects.iter().map(|project| project.online_count).sum();

    println!();
    println!("  {}", client.base().style(theme::strong()));

    if let Some(version) = version {
        let mine = env!("CARGO_PKG_VERSION");
        let note = if version.platform == mine {
            String::new()
        } else {
            format!(", este binario es {mine}")
        };

        println!(
            "  {}{}",
            format!("servidor {}", version.platform).style(theme::muted()),
            note.style(theme::muted()),
        );
    }

    println!(
        "  {} proyectos, {} servicios, {} en marcha",
        projects.len().style(theme::strong()),
        services.style(theme::strong()),
        if online == services && services > 0 {
            format!("{}", online.style(theme::success()))
        } else if online == 0 && services > 0 {
            format!("{}", online.style(theme::danger()))
        } else {
            format!("{}", online.style(theme::warning()))
        },
    );
    println!();

    let mut table = Table::new(&["proyecto", "entorno", "servicios", "estado"]);

    for project in &projects {
        let dots: String = project
            .services
            .iter()
            .map(|service| theme::state_dot(&service.state))
            .collect::<Vec<_>>()
            .join(" ");

        table.push(vec![
            Cell::styled(project.name.clone(), theme::strong()),
            Cell::styled(project.environment_name.clone(), theme::muted()),
            Cell::plain(format!(
                "{}/{}",
                project.online_count, project.service_count
            )),
            Cell::drawn(dots),
        ]);
    }

    if table.is_empty() {
        println!(
            "  {}",
            "Todavía no hay ningún proyecto.".style(theme::muted())
        );
    } else {
        table.print();
    }
    println!();

    Ok(())
}

pub async fn projects(client: &ApiClient, format: Format) -> Result<()> {
    let projects = client.projects().await?;

    if format.answered_in_json(&projects) {
        return Ok(());
    }

    let mut table = Table::new(&["id", "nombre", "slug", "servicios"]);

    for project in &projects {
        table.push(vec![
            Cell::styled(project.id.clone(), theme::muted()),
            Cell::styled(
                if project.favorite {
                    format!("★ {}", project.name)
                } else {
                    project.name.clone()
                },
                theme::strong(),
            ),
            Cell::plain(project.slug.clone()),
            Cell::plain(format!(
                "{}/{}",
                project.online_count, project.service_count
            )),
        ]);
    }

    table.print_or("Todavía no hay ningún proyecto.");
    Ok(())
}

pub async fn create_project(
    client: &ApiClient,
    name: &str,
    description: Option<&str>,
    workspace_reference: Option<&str>,
) -> Result<()> {
    let workspace = match workspace_reference {
        Some(reference) => Some(client.find_workspace(Some(reference)).await?),
        None => None,
    };

    let project = client
        .create_project(name, description, workspace.as_ref().map(|w| w.id.as_str()))
        .await?;

    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        project.name.style(theme::strong()),
        format!("({})", project.slug).style(theme::muted()),
    );
    println!(
        "  {}",
        format!("fundaia new {} <nombre> --repo <owner/repo>", project.slug).style(theme::muted()),
    );

    Ok(())
}

pub async fn rename_project(
    client: &ApiClient,
    project_reference: &str,
    name: Option<&str>,
    description: Option<&str>,
) -> Result<()> {
    if name.is_none() && description.is_none() {
        bail!("no has pedido ningún cambio. Pasa un nombre o `--description`");
    }

    let project = client.find_project(project_reference).await?;
    client
        .rename_project(&project.id, name, description)
        .await?;

    println!(
        "  {} {} {} {}",
        theme::CHECK.style(theme::success()),
        project.name.style(theme::muted()),
        theme::ARROW,
        name.unwrap_or(&project.name).style(theme::strong()),
    );

    Ok(())
}

pub async fn delete_project(
    client: &ApiClient,
    project_reference: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;

    if confirmation != Some(project.name.as_str()) && confirmation != Some(project.slug.as_str()) {
        if !format.is_json() {
            if let Ok(answer) = client.deletion_preview(&project.id).await {
                deletion::print(&answer.body);
                println!();
            }
        }
        return Err(Refused::invalid(format!(
            "eliminar `{}` borra sus servicios, sus volúmenes con lo que tengan dentro y sus copias. Repite el nombre con --confirm {}",
            project.name,
            project.slug,
        ))
        .into());
    }

    let deletion = client
        .delete_project(&project.id, confirmation.unwrap_or_default())
        .await?;

    if format.answered_in_json(&serde_json::json!({ "deleted": project.id, "dns": deletion.dns })) {
        return Ok(());
    }

    println!(
        "  {} {} eliminado",
        theme::CHECK.style(theme::success()),
        project.name.style(theme::strong()),
    );
    println!(
        "  {} servicios, contenedores, volúmenes, copias y dominios",
        theme::ARROW.style(theme::muted()),
    );
    dns::print_cleanup(&deletion.dns);

    Ok(())
}

pub async fn move_project(
    client: &ApiClient,
    project_reference: &str,
    workspace_reference: &str,
) -> Result<()> {
    let (project, workspace) = tokio::join!(
        client.find_project(project_reference),
        client.find_workspace(Some(workspace_reference))
    );
    let (project, workspace) = (project?, workspace?);

    client.move_project(&project.id, &workspace.id).await?;

    println!(
        "  {} {} {} {}",
        theme::CHECK.style(theme::success()),
        project.name.style(theme::strong()),
        theme::ARROW,
        workspace.name.style(theme::strong()),
    );
    println!(
        "  {}",
        "Todo el que comparte ese espacio lo ve.".style(theme::muted()),
    );

    Ok(())
}

pub async fn favorite_project(
    client: &ApiClient,
    project_reference: &str,
    favorite: bool,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.favorite_project(&project.id, favorite).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        project.name.style(theme::strong()),
        if answer.body.favorite {
            "está en favoritos, así que sale el primero en tus listas"
        } else {
            "ya no está en favoritos"
        }
        .style(theme::muted()),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_read_a_look_at_what_deleting_a_project_would_take() {
        let cli = Cli::try_parse_from(["fundaia", "project", "deletion", "tienda"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Project { command: ProjectCommand::Deletion { project } } if project == "tienda"
        ));
    }
}
