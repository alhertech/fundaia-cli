use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use clap::{Args, Subcommand};
use futures_util::StreamExt;
use owo_colors::OwoColorize;

use crate::api::client::{Answer, ApiClient};
use crate::api::models::ExportPage;
use crate::commands::backups;
use crate::commands::flags::ProtectedEnvFlag;
use crate::commands::upload::human_size;
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

pub mod listing;
pub mod platform;
pub mod restore;
pub mod wording;

#[derive(Subcommand)]
pub enum BackupCommand {
    /// List them, with the schedule and when the next one lands.
    ///
    /// Cada copia con su origen, su método (volcado de PostgreSQL o copia del
    /// volumen), cuánto tardó y, con remoto, en qué estado está cada una de sus
    /// dos réplicas en Drive, la cifrada y la sin cifrar. Mientras una corre,
    /// también su fase.
    List { project: String, service: String },

    /// Una copia, por su id, con su método, su duración, si está cifrada en el
    /// servidor, cómo se puede restaurar y la ruta de cada réplica en Drive.
    Show {
        /// El id que da `backups list`.
        backup_id: String,
    },

    /// Take one now. Waits for it.
    New { project: String, service: String },

    /// Which schedules run (daily, weekly, monthly). With none, it stops copying.
    Schedule {
        project: String,
        service: String,

        /// Any of `daily`, `weekly`, `monthly`, comma separated.
        #[arg(value_delimiter = ',')]
        schedules: Vec<String>,
    },

    /// Restaura una copia y espera, enseñando cada fase.
    ///
    /// Encima de lo que hay, antes guarda una copia de cómo está. Un volcado de
    /// PostgreSQL se restaura sin cortar el servicio, porque las consultas esperan unos
    /// segundos en el pooler mientras cambia de instancia, y durante 24 h se
    /// puede volver atrás con `backups rollback`. Una copia del volumen detiene
    /// el servicio mientras se sobrescribe, y antes de empezar dice cuántos
    /// segundos. Con
    /// `--new-environment` los datos van a un entorno nuevo, copia del de la
    /// copia, y el original no se toca. Si falla, sale con 11.
    Restore(BackupRestoreArgs),

    /// Las últimas restauraciones de un servicio, con su fase y si aún se
    /// pueden deshacer.
    Restores { project: String, service: String },

    /// Deshace una restauración encima de una base, dentro de las 24 h
    /// siguientes, y espera.
    ///
    /// La base vuelve a la instancia que tenía antes, con la misma pausa de las
    /// consultas en el pooler. Lo escrito desde la restauración se pierde.
    Rollback {
        /// El id que dan `backups restore` y `backups restores`.
        restore_id: String,

        /// El id de la restauración otra vez.
        #[arg(long, value_name = "ID")]
        confirm: Option<String>,

        #[command(flatten)]
        protected: ProtectedEnvFlag,
    },

    /// Las copias de la plataforma en Drive (las bases de cada versión y la
    /// sincronización nocturna), con la última, cuántas hay y cuánto ocupan.
    /// Solo para quien administra la instancia.
    Platform,

    /// Keep one past its retention.
    Keep { backup_id: String },

    /// Let retention have it again.
    Unkeep { backup_id: String },

    /// Delete one now.
    Remove { backup_id: String },

    /// Download one, the volume as a .tar.gz streamed to a file.
    ///
    /// The file is named as the server suggests (volume, day and id) unless
    /// `-o` says otherwise, and is written beside it until the download ends.
    Download {
        /// The id `backups list` or `backups export` shows.
        backup_id: String,

        /// Where to write it.
        #[arg(long = "output", short = 'o', value_name = "FILE")]
        file: Option<String>,

        /// Replace the file if it already exists.
        #[arg(long)]
        force: bool,
    },

    /// Every volume of a project with its latest copy, which is what to download to take it away.
    Export { project: String },

    /// Take a copy of every volume of a project that has none yet, and wait for them.
    Prepare { project: String },
}

#[derive(Args)]
pub struct BackupRestoreArgs {
    /// El id que da `backups list`.
    pub backup_id: String,

    /// El id de la copia otra vez.
    #[arg(long, value_name = "ID")]
    pub confirm: Option<String>,

    /// Restaura en un entorno nuevo con este nombre, sin tocar el original.
    #[arg(long, value_name = "NOMBRE")]
    pub new_environment: Option<String>,

    #[command(flatten)]
    pub protected: ProtectedEnvFlag,
}

pub async fn run(client: &ApiClient, command: BackupCommand, format: Format) -> Result<()> {
    match command {
        BackupCommand::List { project, service } => {
            listing::list(client, &project, &service, format).await
        }
        BackupCommand::Show { backup_id } => listing::show(client, &backup_id, format).await,
        BackupCommand::New { project, service } => take_backup(client, &project, &service).await,
        BackupCommand::Schedule {
            project,
            service,
            schedules,
        } => schedule_backups(client, &project, &service, &schedules).await,
        BackupCommand::Restore(arguments) => {
            let options = restore::RestoreOptions {
                backup_id: &arguments.backup_id,
                confirmation: arguments.confirm.as_deref(),
                new_environment: arguments.new_environment.as_deref(),
            };
            restore::restore(&arguments.protected.applied_to(client), options, format).await
        }
        BackupCommand::Restores { project, service } => {
            listing::restores(client, &project, &service, format).await
        }
        BackupCommand::Rollback {
            restore_id,
            confirm,
            protected,
        } => {
            restore::rollback(
                &protected.applied_to(client),
                &restore_id,
                confirm.as_deref(),
                format,
            )
            .await
        }
        BackupCommand::Platform => platform::platform(client, format).await,
        BackupCommand::Keep { backup_id } => lock_backup(client, &backup_id, true).await,
        BackupCommand::Unkeep { backup_id } => lock_backup(client, &backup_id, false).await,
        BackupCommand::Remove { backup_id } => delete_backup(client, &backup_id).await,
        BackupCommand::Download {
            backup_id,
            file,
            force,
        } => download(client, &backup_id, file.as_deref(), force, format).await,
        BackupCommand::Export { project } => export(client, &project, false, format).await,
        BackupCommand::Prepare { project } => export(client, &project, true, format).await,
    }
}

pub fn archive_name(disposition: Option<&str>, backup_id: &str) -> String {
    disposition
        .and_then(|header| header.split("filename=").nth(1))
        .map(|name| {
            name.split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .trim_matches('"')
        })
        .and_then(|name| name.rsplit(['/', '\\']).next())
        .filter(|name| !name.is_empty() && !name.starts_with('.'))
        .map_or_else(|| format!("{backup_id}.tar.gz"), str::to_owned)
}

fn partial_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".part");
    PathBuf::from(name)
}

pub async fn download(
    client: &ApiClient,
    backup_id: &str,
    into: Option<&str>,
    force: bool,
    format: Format,
) -> Result<()> {
    let response = client.open_backup_download(backup_id).await?;
    let disposition = response
        .headers()
        .get(reqwest::header::CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let target = PathBuf::from(into.map_or_else(
        || archive_name(disposition.as_deref(), backup_id),
        str::to_owned,
    ));

    if target.exists() && !force {
        return Err(Refused::invalid(format!(
            "{} ya existe. Elige otro nombre con -o o sustitúyelo con --force",
            target.display()
        ))
        .into());
    }

    let partial = partial_path(&target);
    let written = stream_into(response, &partial).await;
    let bytes = match written {
        Ok(bytes) => bytes,
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            return Err(error);
        }
    };
    std::fs::rename(&partial, &target)
        .with_context(|| format!("could not write {}", target.display()))?;

    if format.is_json() {
        format.emit(&serde_json::json!({ "path": target.display().to_string(), "bytes": bytes }));
        return Ok(());
    }
    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        target.display().to_string().style(theme::strong()),
        format!("({})", human_size(bytes)).style(theme::muted())
    );
    Ok(())
}

async fn stream_into(response: reqwest::Response, partial: &Path) -> Result<u64> {
    let mut file = std::fs::File::create(partial)
        .with_context(|| format!("could not write {}", partial.display()))?;
    let mut stream = response.bytes_stream();
    let mut bytes = 0u64;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.context("the download was cut")?;
        file.write_all(&chunk)
            .with_context(|| format!("could not write {}", partial.display()))?;
        bytes += chunk.len() as u64;
    }
    file.flush()
        .with_context(|| format!("could not write {}", partial.display()))?;
    Ok(bytes)
}

pub async fn export(
    client: &ApiClient,
    project_reference: &str,
    prepare: bool,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = if prepare {
        client.prepare_project_export(&project.id).await?
    } else {
        client.project_export(&project.id).await?
    };

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_export(&project.name, &answer);
    Ok(())
}

fn print_export(project_name: &str, answer: &Answer<ExportPage>) {
    let volumes = &answer.body.volumes;
    if volumes.is_empty() {
        println!(
            "`{}` no tiene volúmenes, así que su manifiesto (`fundaia export`) es todo lo que hay que llevarse.",
            sanitise::plain(project_name)
        );
        return;
    }

    let mut table = Table::new(&["volumen", "copia", "hecha", "tamaño"]);
    let mut missing = 0;
    for entry in volumes {
        match &entry.backup {
            Some(backup) => table.push(vec![
                Cell::styled(entry.volume_name.clone(), theme::strong()),
                Cell::styled(backup.id.clone(), theme::muted()),
                Cell::plain(time::calendar_day(&backup.created_at)),
                Cell::plain(human_size(backup.size_bytes)),
            ]),
            None => {
                missing += 1;
                table.push(vec![
                    Cell::styled(entry.volume_name.clone(), theme::strong()),
                    Cell::styled("ninguna", theme::warning()),
                    Cell::styled("", theme::muted()),
                    Cell::styled("", theme::muted()),
                ]);
            }
        }
    }
    table.print();

    println!();
    if missing > 0 {
        println!(
            "  {}",
            format!(
                "{missing} volumen(es) sin copia. Hazlas con `fundaia backups prepare {}`.",
                sanitise::plain(project_name)
            )
            .style(theme::warning())
        );
    }
    println!(
        "  {}",
        "Descarga cada copia con `fundaia backups download <copia>` y el manifiesto con `fundaia export`."
            .style(theme::muted())
    );
}

pub async fn take_backup(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    println!(
        "  {} copiando el volumen de {}…",
        theme::ARROW.style(theme::muted()),
        service.name.style(theme::strong()),
    );

    let backup = client.take_backup(&service.id).await?;

    if backup.status == "failed" {
        bail!(
            "la copia falló ({})",
            backup
                .failure_message
                .unwrap_or_else(|| "sin motivo".to_owned())
        );
    }

    println!(
        "  {} copia {} hecha, {}, {}",
        theme::CHECK.style(theme::success()),
        backup.id.style(theme::strong()),
        backups::wording::method_long(backup.method),
        backups::wording::duration(backup.duration_ms),
    );
    for replica in backups::wording::replicas_of(&backup) {
        let state = backups::wording::replica_state(&replica);
        println!(
            "  {} réplica en Drive {}",
            theme::ARROW.style(theme::muted()),
            backups::wording::replica_mark(&replica, None)
                .style(backups::wording::replica_style(state)),
        );
    }

    Ok(())
}

pub async fn schedule_backups(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    schedules: &[String],
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    let applied = client.schedule_backups(&service.id, schedules).await?;

    if applied.is_empty() {
        println!(
            "  {} {} ya no se copia solo",
            theme::CHECK.style(theme::success()),
            service.name.style(theme::strong()),
        );
        println!(
            "  {}",
            "Las copias que ya existen se quedan donde están.".style(theme::muted())
        );
        return Ok(());
    }

    println!(
        "  {} {} se copiará ({})",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
        applied.join(", ").style(theme::strong()),
    );

    Ok(())
}

pub async fn lock_backup(client: &ApiClient, backup_id: &str, locked: bool) -> Result<()> {
    let backup = client.lock_backup(backup_id, locked).await?;

    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        backup.id.style(theme::strong()),
        if locked {
            "guardada, así que la retención ya no la borrará"
        } else {
            "vuelve a estar sujeta a la retención"
        },
    );

    Ok(())
}

pub async fn delete_backup(client: &ApiClient, backup_id: &str) -> Result<()> {
    client.delete_backup(backup_id).await?;
    println!(
        "  {} copia {} eliminada",
        theme::CHECK.style(theme::success()),
        backup_id.style(theme::strong()),
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_name_the_file_as_the_server_suggests() {
        assert_eq!(
            archive_name(
                Some("attachment; filename=\"data-2026-08-29-bkp_1.tar.gz\""),
                "bkp_1"
            ),
            "data-2026-08-29-bkp_1.tar.gz"
        );
    }

    #[test]
    fn it_should_name_the_file_after_the_backup_without_a_suggestion() {
        assert_eq!(archive_name(None, "bkp_1"), "bkp_1.tar.gz");
    }

    #[test]
    fn it_should_never_let_the_server_choose_a_directory() {
        assert_eq!(
            archive_name(Some("attachment; filename=\"../../etc/passwd\""), "bkp_1"),
            "passwd"
        );
    }

    #[test]
    fn it_should_refuse_a_hidden_file_name() {
        assert_eq!(
            archive_name(Some("attachment; filename=\".bashrc\""), "bkp_1"),
            "bkp_1.tar.gz"
        );
    }

    #[test]
    fn it_should_write_beside_the_target_until_the_download_ends() {
        assert_eq!(
            partial_path(Path::new("copia.tar.gz")),
            PathBuf::from("copia.tar.gz.part")
        );
    }
}
