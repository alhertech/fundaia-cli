use anyhow::Result;
use owo_colors::OwoColorize;

use super::wording::{
    backup_phase, backup_status, backup_status_style, drive_column, duration, in_place_sentence,
    method_long, method_short, origin, replica_kind, replica_location, replica_mark, replica_state,
    replica_style, replicas_of, restore_mode, restore_phase, restore_status, restore_status_style,
};
use crate::api::client::ApiClient;
use crate::api::models::backups::{Backup, BackupsPage, Replica, ReplicaKind, Restore};
use crate::commands::upload::human_size;
use crate::output::Format;
use crate::render::table::{display_width, Cell, Table};
use crate::render::time::{elapsed, until, when};
use crate::render::{sanitise, theme};

pub async fn list(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let answer = client.backups(&service.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let page = &answer.body;
    if !page.supported {
        println!(
            "`{}` no tiene volumen, así que no hay nada que copiar.",
            sanitise::plain(&service.name)
        );
        return Ok(());
    }

    print_settings(page);
    backups_table(page).print_or(format_args!(
        "Todavía no hay ninguna copia de `{}`.",
        sanitise::plain(&service.name)
    ));
    Ok(())
}

fn print_settings(page: &BackupsPage) {
    let schedules = if page.schedules.is_empty() {
        "ninguna, así que este servicio no se copia solo".to_owned()
    } else {
        page.schedules
            .iter()
            .map(|schedule| origin(Some(schedule)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut fields = vec![("programación", schedules)];
    if let Some(next) = &page.next_at {
        fields.push((
            "siguiente",
            format!("{} ({})", sanitise::plain(next), until(next)),
        ));
    }
    fields.extend(remote_fields(page));

    println!();
    print_fields(&fields);
    println!();
}

fn remote_fields(page: &BackupsPage) -> Vec<(&'static str, String)> {
    if !page.remotes.is_empty() {
        return page
            .remotes
            .iter()
            .map(|remote| {
                let label = match remote.kind {
                    ReplicaKind::Encrypted => "drive cifrado",
                    ReplicaKind::Plain => "drive sin cifrar",
                    ReplicaKind::Unknown => "drive",
                };
                (label, sanitise::plain(&remote.remote))
            })
            .collect();
    }
    let legacy = page.remote.as_deref().map_or_else(
        || "ninguno, así que las copias están solo en esta máquina".to_owned(),
        sanitise::plain,
    );
    vec![("remoto", legacy)]
}

fn backups_table(page: &BackupsPage) -> Table {
    let any_running = page.backups.iter().any(Backup::is_running);
    let replicates = page.replicates();

    let mut headers = vec!["id", "origen", "método", "tamaño", "duración", "estado"];
    if any_running {
        headers.push("fase");
    }
    if replicates {
        headers.push("drive");
    }
    headers.push("hecha");

    let mut table = Table::new(&headers);
    for backup in &page.backups {
        let mut row = vec![
            Cell::styled(backup.id.clone(), theme::muted()),
            Cell::plain(origin(backup.schedule.as_deref())),
            Cell::plain(method_short(backup.method)),
            Cell::plain(human_size(backup.size_bytes)),
            Cell::plain(duration(backup.duration_ms)),
            Cell::styled(backup_status(backup), backup_status_style(&backup.status)),
        ];
        if any_running {
            row.push(match backup.phase.as_deref() {
                Some(phase) => Cell::styled(backup_phase(phase), theme::accent()),
                None => Cell::styled("", theme::muted()),
            });
        }
        if replicates {
            let (text, style) = drive_column(backup);
            row.push(Cell::styled(text, style));
        }
        row.push(Cell::styled(backup.created_at.clone(), theme::muted()));
        table.push(row);
    }
    table
}

pub async fn show(client: &ApiClient, backup_id: &str, format: Format) -> Result<()> {
    let answer = client.backup(backup_id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_backup(&answer.body.backup);
    Ok(())
}

fn print_backup(backup: &Backup) {
    println!();
    println!(
        "  {}: {}",
        backup.id.style(theme::strong()),
        backup_status(backup).style(backup_status_style(&backup.status)),
    );
    println!();
    print_fields(&backup_fields(backup));

    let replicas = replicas_of(backup);
    if !replicas.is_empty() {
        println!();
        println!("  {}", "Drive".style(theme::strong()));
        let width = replicas
            .iter()
            .map(|replica| display_width(replica_kind(replica.kind)))
            .max()
            .unwrap_or(0);
        for replica in &replicas {
            print_replica(replica, width);
        }
    }
    println!();
}

fn backup_fields(backup: &Backup) -> Vec<(&'static str, String)> {
    let mut fields = vec![
        ("origen", origin(backup.schedule.as_deref())),
        ("método", method_long(backup.method).to_owned()),
        ("tamaño", human_size(backup.size_bytes)),
        (
            "hecha",
            format!(
                "{} ({})",
                sanitise::plain(&backup.created_at),
                when(&backup.created_at)
            ),
        ),
        ("duración", duration(backup.duration_ms)),
    ];
    if let Some(phase) = &backup.phase {
        fields.push(("fase", backup_phase(phase)));
    }
    if let Some(encrypted) = backup.encrypted {
        fields.push((
            "en el servidor",
            if encrypted { "cifrada" } else { "sin cifrar" }.to_owned(),
        ));
    }
    if backup.locked {
        fields.push((
            "guardada",
            "sí, así que la retención no la borrará".to_owned(),
        ));
    }
    if let Some(reason) = &backup.failure_message {
        fields.push(("fallo", sanitise::plain(reason)));
    }
    if let Some(restorable) = &backup.restorable {
        fields.push((
            "restaurar encima",
            in_place_sentence(restorable, backup.stop_seconds()),
        ));
        fields.push((
            "en entorno nuevo",
            if restorable.new_environment {
                "sí"
            } else {
                "no"
            }
            .to_owned(),
        ));
    }
    fields
}

fn print_replica(replica: &Replica, width: usize) {
    let state = replica_state(replica);
    let kind = replica_kind(replica.kind);
    let padding = " ".repeat(width.saturating_sub(display_width(kind)));
    let mark = replica_mark(replica, None);
    let status = mark.strip_prefix(kind).unwrap_or(&mark).trim_start();
    let uploaded = replica
        .uploaded_at
        .as_deref()
        .map_or_else(String::new, |at| format!(", {}", when(at)));
    println!(
        "    {kind}{padding}  {}{}",
        status.style(replica_style(state)),
        uploaded.style(theme::muted()),
    );
    if !replica.path.is_empty() || !replica.remote.is_empty() {
        println!(
            "    {}  {}",
            " ".repeat(width),
            replica_location(replica).style(theme::muted()),
        );
    }
}

pub async fn restores(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let answer = client.service_restores(&service.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!();
    restores_table(&answer.body.restores).print_or(format_args!(
        "`{}` no tiene ninguna restauración todavía.",
        sanitise::plain(&service.name)
    ));
    if let Some(undoable) = answer
        .body
        .restores
        .iter()
        .find(|restore| restore.can_rollback)
    {
        println!();
        println!(
            "  {}",
            format!(
                "Se puede volver a como estaba antes de {0} con `fundaia backups rollback {0} --confirm {0}`",
                undoable.id
            )
            .style(theme::muted())
        );
    }
    println!();
    Ok(())
}

fn restores_table(restores: &[Restore]) -> Table {
    let mut table = Table::new(&[
        "id",
        "copia",
        "modo",
        "estado",
        "fase",
        "empezada",
        "duración",
        "volver",
    ]);
    for restore in restores {
        let phase = match restore.phase.as_deref() {
            Some(phase) if restore.status.in_flight() => restore_phase(phase),
            _ => String::new(),
        };
        table.push(vec![
            Cell::styled(restore.id.clone(), theme::muted()),
            Cell::plain(restore.backup_id.clone()),
            Cell::plain(restore_mode(restore.mode)),
            Cell::styled(
                restore_status(restore.status),
                restore_status_style(restore.status),
            ),
            Cell::styled(phase, theme::accent()),
            Cell::styled(when(&restore.started_at), theme::muted()),
            Cell::plain(elapsed(&restore.started_at, restore.finished_at.as_deref())),
            if restore.can_rollback {
                Cell::styled("se puede", theme::success())
            } else {
                Cell::styled("no", theme::muted())
            },
        ]);
    }
    table
}

pub fn print_fields(fields: &[(&str, String)]) {
    let width = fields
        .iter()
        .map(|(label, _)| display_width(label))
        .max()
        .unwrap_or(0);
    for (label, value) in fields {
        let padding = " ".repeat(width.saturating_sub(display_width(label)));
        println!(
            "  {}{padding}  {}",
            label.style(theme::muted()),
            value.style(theme::strong())
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(body: serde_json::Value) -> BackupsPage {
        serde_json::from_value(body).unwrap()
    }

    fn rendered(table: &Table) -> String {
        theme::silenced(|| table.rendered())
    }

    fn header_of(table: &Table) -> String {
        rendered(table)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    fn running_and_replicated() -> BackupsPage {
        page(serde_json::json!({
            "supported": true,
            "remotes": [
                { "kind": "encrypted", "remote": "drive-crypt:", "encrypted": true },
                { "kind": "plain", "remote": "drive:", "encrypted": false }
            ],
            "backups": [
                {
                    "id": "bkp_2", "status": "running", "createdAt": "2026-11-16T10:00:00.000Z",
                    "method": "postgres-dump", "phase": "dumping"
                },
                {
                    "id": "bkp_1", "status": "ready", "createdAt": "2026-11-15T10:00:00.000Z",
                    "method": "volume", "durationMs": 8123, "sizeBytes": 2048,
                    "replicas": [
                        { "kind": "encrypted", "remote": "drive-crypt:", "path": "a", "uploadedAt": "2026-11-15T10:01:00.000Z", "error": null },
                        { "kind": "plain", "remote": "drive:", "path": "a", "uploadedAt": null, "error": "sin espacio" }
                    ]
                }
            ]
        }))
    }

    #[test]
    fn it_should_add_the_phase_column_while_a_copy_runs() {
        let header = header_of(&backups_table(&running_and_replicated()));
        assert!(header.contains("FASE"));
    }

    #[test]
    fn it_should_leave_the_phase_column_out_when_nothing_runs() {
        let quiet = page(serde_json::json!({
            "supported": true,
            "backups": [{ "id": "bkp_1", "status": "ready", "createdAt": "2026-11-15T10:00:00.000Z" }]
        }));
        assert!(!header_of(&backups_table(&quiet)).contains("FASE"));
    }

    #[test]
    fn it_should_show_method_duration_and_drive_columns() {
        let header = header_of(&backups_table(&running_and_replicated()));
        assert_eq!(
            header.split_whitespace().collect::<Vec<_>>(),
            vec![
                "ID",
                "ORIGEN",
                "MÉTODO",
                "TAMAÑO",
                "DURACIÓN",
                "ESTADO",
                "FASE",
                "DRIVE",
                "HECHA"
            ]
        );
    }

    #[test]
    fn it_should_mark_each_replica_in_the_drive_column() {
        let text = rendered(&backups_table(&running_and_replicated()));
        assert!(text.contains("cifrada ✓, sin cifrar ✗ sin espacio"));
    }

    #[test]
    fn it_should_leave_the_drive_column_out_without_any_remote() {
        let local = page(serde_json::json!({
            "supported": true,
            "backups": [{ "id": "bkp_1", "status": "ready", "createdAt": "2026-11-15T10:00:00.000Z" }]
        }));
        assert!(!header_of(&backups_table(&local)).contains("DRIVE"));
    }

    #[test]
    fn it_should_name_both_remotes_in_the_settings() {
        let labels: Vec<&str> = remote_fields(&running_and_replicated())
            .into_iter()
            .map(|(label, _)| label)
            .collect();
        assert_eq!(labels, vec!["drive cifrado", "drive sin cifrar"]);
    }

    #[test]
    fn it_should_say_whether_the_copy_is_encrypted_on_the_server() {
        let mut backup = running_and_replicated().backups.remove(1);
        backup.encrypted = Some(true);
        assert!(backup_fields(&backup)
            .iter()
            .any(|(label, value)| *label == "en el servidor" && value == "cifrada"));
    }
}
