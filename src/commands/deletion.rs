use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{DeletionPreview, DeletionService, DeletionVolume};
use crate::commands::read::human_size;
use crate::output::Format;
use crate::render::{sanitise, theme};

pub async fn preview(client: &ApiClient, project_reference: &str, format: Format) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.deletion_preview(&project.id).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print(&answer.body);
    Ok(())
}

pub fn print(preview: &DeletionPreview) {
    for line in lines(preview) {
        println!("{line}");
    }
}

pub fn lines(preview: &DeletionPreview) -> Vec<String> {
    let mut lines = vec![
        String::new(),
        format!(
            "  Eliminar {} borra esto y no se puede deshacer",
            sanitise::plain(&preview.name).style(theme::strong()),
        ),
    ];

    for environment in &preview.environments {
        lines.push(String::new());
        lines.push(format!(
            "  Entorno {}",
            sanitise::plain(&environment.name).style(theme::strong()),
        ));
        if environment.services.is_empty() && environment.loose_volumes.is_empty() {
            lines.push(format!("    {}", "Ningún servicio".style(theme::muted())));
        }
        for service in &environment.services {
            lines.push(format!("    {}", sanitise::plain(&service.name)));
            lines.extend(service_lines(service));
        }
        for volume in &environment.loose_volumes {
            lines.push(format!("    {}", loose_volume_line(volume)));
        }
    }

    lines.push(String::new());
    lines.push(format!(
        "  {}",
        "También sus contenedores, sus variables, sus despliegues y su historial."
            .style(theme::muted()),
    ));
    lines.push(format!(
        "  {}",
        "No se tocan tu código en GitHub ni tus facturas.".style(theme::muted()),
    ));

    if preview.outside_references > 0 {
        lines.push(String::new());
        lines.push(format!(
            "  {} {}",
            "!".style(theme::warning()),
            blocked(preview.outside_references),
        ));
    }

    lines
}

fn service_lines(service: &DeletionService) -> Vec<String> {
    let mut lines: Vec<String> = service
        .volumes
        .iter()
        .map(|volume| format!("      {}", volume_line(volume)))
        .collect();

    lines.extend(
        service
            .domains
            .iter()
            .map(|host| format!("      Dominio {}", sanitise::plain(host))),
    );

    if service.backups > 0 {
        lines.push(format!(
            "      {}",
            backups_line(service.backups, service.backup_bytes)
        ));
    }

    lines
}

fn volume_line(volume: &DeletionVolume) -> String {
    let name = sanitise::plain(&volume.name);
    if volume.measured {
        format!("Volumen {name} con {}", human_size(volume.used_bytes))
    } else {
        format!("Volumen {name}, sin medir todavía")
    }
}

fn loose_volume_line(volume: &DeletionVolume) -> String {
    let name = sanitise::plain(&volume.name);
    if volume.measured {
        format!(
            "Volumen {name} sin servicio, con {}",
            human_size(volume.used_bytes)
        )
    } else {
        format!("Volumen {name} sin servicio, sin medir todavía")
    }
}

fn backups_line(count: u64, bytes: u64) -> String {
    if count == 1 {
        format!("1 copia de seguridad de {}", human_size(bytes))
    } else {
        format!(
            "{count} copias de seguridad, {} en total",
            human_size(bytes)
        )
    }
}

fn blocked(count: u64) -> String {
    if count == 1 {
        "Una variable de otro proyecto apunta a un servicio de este. Desconéctala primero o no se podrá eliminar.".to_owned()
    } else {
        format!("{count} variables de otros proyectos apuntan a servicios de este. Desconéctalas primero o no se podrá eliminar.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview(json: serde_json::Value) -> DeletionPreview {
        serde_json::from_value(json).expect("a deletion preview")
    }

    fn tienda() -> DeletionPreview {
        preview(serde_json::json!({
            "projectId": "prj_1",
            "name": "Tienda",
            "slug": "tienda",
            "environments": [{
                "name": "production",
                "services": [{
                    "name": "api",
                    "volumes": [
                        { "name": "postgres-data", "usedBytes": 1_610_612_736u64, "measured": true },
                        { "name": "uploads", "usedBytes": 0, "measured": false }
                    ],
                    "domains": ["tienda-api.fundaia.com"],
                    "backups": 3,
                    "backupBytes": 471_859_200u64
                }],
                "looseVolumes": [{ "name": "cache", "usedBytes": 2048, "measured": true }]
            }],
            "outsideReferences": 0
        }))
    }

    fn drawn(preview: &DeletionPreview) -> String {
        theme::silenced(|| lines(preview)).join("\n")
    }

    #[test]
    fn it_should_read_the_preview_the_server_answers() {
        assert_eq!(
            tienda().environments[0].services[0].volumes[0].name,
            "postgres-data"
        );
    }

    #[test]
    fn it_should_say_the_space_a_volume_uses() {
        assert!(drawn(&tienda()).contains("Volumen postgres-data con 1,5 GB"));
    }

    #[test]
    fn it_should_say_a_volume_nobody_measured_yet() {
        assert!(drawn(&tienda()).contains("Volumen uploads, sin medir todavía"));
    }

    #[test]
    fn it_should_list_the_hostnames_of_a_service() {
        assert!(drawn(&tienda()).contains("Dominio tienda-api.fundaia.com"));
    }

    #[test]
    fn it_should_add_up_the_backups_of_a_service() {
        assert!(drawn(&tienda()).contains("3 copias de seguridad, 450,0 MB en total"));
    }

    #[test]
    fn it_should_say_one_backup_in_the_singular() {
        assert_eq!(backups_line(1, 2048), "1 copia de seguridad de 2,0 KB");
    }

    #[test]
    fn it_should_list_a_volume_no_service_holds() {
        assert!(drawn(&tienda()).contains("Volumen cache sin servicio, con 2,0 KB"));
    }

    #[test]
    fn it_should_say_what_stays() {
        assert!(drawn(&tienda()).contains("No se tocan tu código en GitHub ni tus facturas."));
    }

    #[test]
    fn it_should_not_warn_when_nothing_outside_points_in() {
        assert!(!drawn(&tienda()).contains("Desconéct"));
    }

    #[test]
    fn it_should_warn_that_variables_outside_block_the_deletion() {
        let pointed_at = DeletionPreview {
            outside_references: 2,
            ..tienda()
        };
        assert!(drawn(&pointed_at)
            .contains("2 variables de otros proyectos apuntan a servicios de este."));
    }

    #[test]
    fn it_should_say_an_empty_environment_has_no_service() {
        let empty = preview(serde_json::json!({
            "name": "Vacío",
            "environments": [{ "name": "production", "services": [], "looseVolumes": [] }]
        }));
        assert!(drawn(&empty).contains("Ningún servicio"));
    }

    #[test]
    fn it_should_strip_escapes_from_names_the_server_sends() {
        let hostile = preview(serde_json::json!({
            "name": "evil\u{1b}[2J",
            "environments": []
        }));
        assert!(!drawn(&hostile).contains('\u{1b}'));
    }
}
