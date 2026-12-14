pub mod listing;
pub mod platform;
pub mod restore;
pub mod wording;

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use futures_util::StreamExt;
use owo_colors::OwoColorize;

use crate::api::client::{Answer, ApiClient};
use crate::api::models::ExportPage;
use crate::commands::upload::human_size;
use crate::exit::Refused;
use crate::output::{self, Format};
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;
use crate::render::time;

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
        output::emit(&serde_json::json!({ "path": target.display().to_string(), "bytes": bytes }));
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
