use anyhow::Result;
use clap::Subcommand;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::Volume;
use crate::commands::flags::ProtectedFlag;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::theme;

#[derive(Subcommand)]
pub enum VolumeCommand {
    List {
        project: String,
        service: String,
    },

    /// Attach one. Nothing is deployed, and it is inside the container from the
    /// next deployment on.
    Add {
        project: String,
        service: String,
        /// Where it is mounted, as an absolute path such as `/data`.
        mount_path: String,
    },

    /// Change how much disk it may hold, by the id `list` shows.
    ///
    /// Nothing is deployed, because the size is a ceiling, not a mount option,
    /// and what is billed is what its files occupy. It is refused when the
    /// space's volumes would add up to more than its plan allows, and when the
    /// volume already holds more than the new size.
    Resize {
        volume_id: String,
        /// The new size in whole gigabytes.
        #[arg(long)]
        gb: u64,
    },

    /// Take one off, by the id `list` shows.
    Remove {
        volume_id: String,

        #[command(flatten)]
        protected: ProtectedFlag,
    },
}

pub async fn run(client: &ApiClient, command: VolumeCommand, format: Format) -> Result<()> {
    match command {
        VolumeCommand::List { project, service } => {
            volumes(client, &project, &service, format).await
        }
        VolumeCommand::Add {
            project,
            service,
            mount_path,
        } => attach_volume(client, &project, &service, &mount_path).await,
        VolumeCommand::Resize { volume_id, gb } => resize_volume(client, &volume_id, gb).await,
        VolumeCommand::Remove {
            volume_id,
            protected,
        } => detach_volume(&protected.applied_to(client), &volume_id).await,
    }
}

pub async fn volumes(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let volumes = client.volumes(&found.id).await?;

    if format.answered_in_json(&volumes) {
        return Ok(());
    }

    let mut table = Table::new(&["ruta", "ocupación", "montado", "id"]);

    for volume in &volumes {
        table.push(vec![
            Cell::styled(volume.mount_path.clone(), theme::strong()),
            occupancy_cell(volume),
            Cell::styled(
                if volume.mounted {
                    "sí"
                } else {
                    "en el próximo despliegue"
                }
                .to_owned(),
                if volume.mounted {
                    theme::success()
                } else {
                    theme::warning()
                },
            ),
            Cell::styled(volume.id.clone(), theme::muted()),
        ]);
    }

    table.print_or(format_args!("`{}` no tiene ningún volumen.", found.name));
    Ok(())
}

fn occupancy_cell(volume: &Volume) -> Cell {
    let Some(percent) = volume.occupancy_percent else {
        return Cell::styled("sin medir".to_owned(), theme::muted());
    };

    let style = match percent {
        0..=79 => theme::muted(),
        80..=99 => theme::warning(),
        _ => theme::danger(),
    };

    Cell::styled(
        format!("{percent} % de {}", format_megabytes(volume.size_limit_mb)),
        style,
    )
}

fn format_megabytes(megabytes: u64) -> String {
    if megabytes >= 1024 && megabytes.is_multiple_of(1024) {
        format!("{} GB", megabytes / 1024)
    } else {
        format!("{megabytes} MB")
    }
}

pub async fn attach_volume(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    mount_path: &str,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let volume = client.attach_volume(&service.id, mount_path).await?;

    println!(
        "  {} {} en {}",
        theme::CHECK.style(theme::success()),
        volume.mount_path.style(theme::strong()),
        service.name.style(theme::strong()),
    );
    println!(
        "  {}",
        "Estará dentro del contenedor a partir del próximo despliegue.".style(theme::muted()),
    );

    Ok(())
}

pub async fn resize_volume(client: &ApiClient, volume_id: &str, gigabytes: u64) -> Result<()> {
    let volume = client.resize_volume(volume_id, gigabytes * 1024).await?;

    println!(
        "  {} {} pasa a {} GB",
        theme::CHECK.style(theme::success()),
        volume.mount_path.style(theme::strong()),
        gigabytes.style(theme::strong()),
    );
    println!(
        "  {}",
        "El contenedor sigue como estaba, porque es un tope, no un montaje. Se cobra lo que ocupa, no el tamaño."
            .style(theme::muted()),
    );

    Ok(())
}

pub async fn detach_volume(client: &ApiClient, volume_id: &str) -> Result<()> {
    client.detach_volume(volume_id).await?;

    println!(
        "  {} volumen {} retirado",
        theme::CHECK.style(theme::success()),
        volume_id.style(theme::strong()),
    );

    Ok(())
}
