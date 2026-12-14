use anyhow::Result;
use owo_colors::OwoColorize;

use super::listing::print_fields;
use crate::api::client::ApiClient;
use crate::api::models::backups::{PlatformBackupKind, PlatformBackups};
use crate::commands::upload::human_size;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::time::when;
use crate::render::{sanitise, theme};

pub async fn platform(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.platform_backups().await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let backups = &answer.body;
    println!();
    let Some(remote) = &backups.remote else {
        println!(
            "  {}",
            "No hay remoto configurado, así que las copias de la plataforma no salen de esta máquina."
                .style(theme::warning())
        );
        println!();
        return Ok(());
    };

    print_fields(&summary_fields(remote, backups));
    println!();
    kinds_table(&backups.kinds)
        .print_or("  Todavía no hay ninguna copia de la plataforma en el remoto.");
    println!();
    Ok(())
}

fn summary_fields(remote: &str, backups: &PlatformBackups) -> Vec<(&'static str, String)> {
    let mut fields = vec![("remoto", sanitise::plain(remote))];
    let heartbeat = backups
        .heartbeat
        .as_ref()
        .and_then(|heartbeat| heartbeat.last_success_at.as_deref())
        .map_or_else(|| "nunca".to_owned(), when);
    fields.push(("sincronización nocturna", heartbeat));
    if let Some(checked) = &backups.checked_at {
        fields.push(("comprobado", when(checked)));
    }
    fields
}

fn kinds_table(kinds: &[PlatformBackupKind]) -> Table {
    let mut table = Table::new(&["tipo", "última", "copias", "tamaño"]);
    for kind in kinds {
        table.push(vec![
            Cell::styled(kind.label.clone(), theme::strong()),
            match kind.latest_at.as_deref() {
                Some(latest) => Cell::plain(when(latest)),
                None => Cell::styled("ninguna", theme::warning()),
            },
            Cell::plain(kind.count.to_string()),
            Cell::plain(human_size(kind.total_bytes)),
        ]);
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backups(body: serde_json::Value) -> PlatformBackups {
        serde_json::from_value(body).unwrap()
    }

    #[test]
    fn it_should_say_the_nightly_sync_never_ran_without_a_heartbeat() {
        let read = backups(serde_json::json!({ "remote": "drive-crypt:releases", "kinds": [] }));
        assert!(summary_fields("drive-crypt:releases", &read)
            .iter()
            .any(|(label, value)| *label == "sincronización nocturna" && value == "nunca"));
    }

    #[test]
    fn it_should_list_each_kind_of_platform_copy() {
        let read = backups(serde_json::json!({
            "remote": "drive-crypt:releases",
            "kinds": [
                { "kind": "platform-databases", "label": "Bases de la plataforma", "latestAt": null, "count": 10, "totalBytes": 2048, "items": [] },
                { "kind": "offsite-sync", "label": "Sincronización nocturna", "latestAt": null, "count": 1, "totalBytes": 1, "items": [] }
            ]
        }));
        let text = theme::silenced(|| kinds_table(&read.kinds).rendered());
        assert_eq!(text.lines().count(), 3);
    }

    #[test]
    fn it_should_read_an_instance_without_a_remote() {
        let read = backups(serde_json::json!({ "remote": null, "kinds": [] }));
        assert!(read.remote.is_none());
    }
}
