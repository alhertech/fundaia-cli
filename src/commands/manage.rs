use anyhow::{bail, Context, Result};
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{Capacity, ProjectNotes, SettingsPatch};
use crate::commands::{deletion, dns};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::{sanitise, theme};

pub async fn capacity(client: &ApiClient, format: Format) -> Result<()> {
    let capacity = client.capacity().await?;

    if format.answered_in_json(&capacity) {
        return Ok(());
    }

    println!();
    println!(
        "  {} de {} MB libres  {}",
        capacity.available_memory_mb.style(theme::strong()),
        capacity.total_memory_mb,
        capacity_detail(&capacity).style(theme::muted()),
    );
    println!(
        "  caben {} servicios más a 512 MB",
        capacity.remaining_at_default_size.style(theme::strong()),
    );
    println!(
        "  {}",
        format!(
            "puertos {} de {}",
            capacity.ports_in_use, capacity.ports_total
        )
        .style(theme::muted()),
    );

    if capacity.running_low {
        println!();
        println!(
            "  {} Queda poco sitio en esta máquina.",
            theme::PENDING.style(theme::warning()),
        );
    }
    println!();

    Ok(())
}

fn capacity_detail(capacity: &Capacity) -> String {
    match capacity.used_memory_mb {
        Some(used) => format!(
            "({used} en uso, {} de margen para el sistema; las filas prometen {})",
            capacity.reserved_memory_mb, capacity.committed_memory_mb
        ),
        None => format!(
            "({} para el sistema, {} comprometidos)",
            capacity.reserved_memory_mb, capacity.committed_memory_mb
        ),
    }
}

pub async fn set_settings(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    patch: SettingsPatch,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    client.update_settings(&service.id, &patch).await?;

    println!(
        "  {} Ajustes de {} guardados",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
    );
    println!(
        "  {}",
        "Los que cambian el contenedor lo reinician. Dormido, los recoge al despertar."
            .style(theme::muted()),
    );

    Ok(())
}

pub async fn encryption(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    enabled: bool,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    println!(
        "  {}",
        if enabled {
            "Cifrando… se reescribe lo que ya está guardado.".style(theme::muted())
        } else {
            "Quitando el cifrado por defecto…".style(theme::muted())
        }
    );

    let outcome = client.set_encryption(&service.id, enabled).await?;

    if !outcome.enabled {
        println!(
            "  {} Cifrado desactivado para lo nuevo en {} bucket(s)",
            theme::CHECK.style(theme::success()),
            outcome.buckets.len(),
        );
        return Ok(());
    }

    println!(
        "  {} Cifrado activado en {} bucket(s), {} objeto(s) reescrito(s)",
        theme::CHECK.style(theme::success()),
        outcome.buckets.len(),
        outcome.re_encrypted,
    );
    println!(
        "  {}",
        "La clave vive en el llavero de la plataforma. Si se pierde, los objetos no se recuperan."
            .style(theme::muted()),
    );

    Ok(())
}

pub async fn expose(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    public: bool,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    let outcome = client.set_public_access(&service.id, public).await?;

    if !public {
        println!(
            "  {} {} sale de internet",
            theme::CHECK.style(theme::success()),
            service.name.style(theme::strong()),
        );
        println!(
            "  {}",
            "Sus dominios quedan apagados y sus registros DNS borrados. Los demás servicios del \
             proyecto lo siguen alcanzando por su nombre."
                .style(theme::muted()),
        );
        return Ok(());
    }

    println!(
        "  {} {} es público",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
    );

    let serving: Vec<_> = outcome
        .domains
        .iter()
        .filter(|domain| domain.enabled)
        .collect();

    if serving.is_empty() {
        println!(
            "  {}",
            "Todavía sin dominio. Dale uno con `fundaia domains add`.".style(theme::muted()),
        );
    } else {
        for domain in serving {
            println!("    https://{}", domain.host);
        }
    }

    Ok(())
}

pub async fn delete(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    if confirmation != Some(service.name.as_str()) {
        return Err(Refused::invalid(format!(
            "escribe `--confirm {}` para eliminarlo, y con él se van sus despliegues, dominios y variables",
            service.name
        ))
        .into());
    }

    let deletion = client.delete_service(&service.service_id).await?;

    if format.answered_in_json(
        &serde_json::json!({ "deleted": service.service_id, "dns": deletion.dns }),
    ) {
        return Ok(());
    }

    println!(
        "  {} {} eliminado",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
    );
    dns::print_cleanup(&deletion.dns);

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

pub async fn rename_service(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    name: &str,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    client.rename_service(&service.service_id, name).await?;

    println!(
        "  {} {} {} {}",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::muted()),
        theme::ARROW,
        name.style(theme::strong()),
    );
    println!(
        "  {} variables y direcciones internas reescritas; el dominio cambia en el siguiente despliegue",
        theme::ARROW.style(theme::muted()),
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

pub async fn disconnect(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    provider_reference: &str,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let pair = client
        .find_services(&project.id, &[service_reference, provider_reference])
        .await?;
    let (consumer, provider) = (&pair[0], &pair[1]);

    let removed = client.disconnect(&consumer.id, &provider.id).await?;

    println!(
        "  {} {} ya no lee nada de {}",
        theme::CHECK.style(theme::success()),
        consumer.name.style(theme::strong()),
        provider.name.style(theme::strong()),
    );
    println!(
        "  {}",
        format!(
            "{} variables retiradas ({})",
            removed.len(),
            removed.join(", ")
        )
        .style(theme::muted()),
    );
    println!(
        "  {}",
        "Despliega el consumidor para que deje de recibirlas.".style(theme::muted()),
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

pub enum PictureChange {
    Show,
    Upload(std::path::PathBuf),
    Find,
    Remove,
}

pub fn picture_words(source: &str, origin: Option<&str>) -> String {
    match (source, origin) {
        ("upload", _) => "subida a mano".to_owned(),
        (_, Some(origin)) => format!("sacada de {origin}"),
        _ => "sacada del repositorio".to_owned(),
    }
}

pub async fn project_picture(
    client: &ApiClient,
    project_reference: &str,
    change: PictureChange,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;

    match change {
        PictureChange::Show => {
            let answer = client.project_picture(&project.id).await?;
            if format.answered_in_json(&answer.raw["project"]["image"]) {
                return Ok(());
            }
            match answer.body.project.image {
                Some(image) => println!(
                    "  {} {}",
                    project.name.style(theme::strong()),
                    picture_words(&image.source, image.origin.as_deref()).style(theme::muted()),
                ),
                None => println!(
                    "  {} {}",
                    project.name.style(theme::strong()),
                    "no tiene foto, así que se dibuja su inicial".style(theme::muted()),
                ),
            }
        }
        PictureChange::Upload(path) => {
            let bytes = std::fs::read(&path)
                .with_context(|| format!("no se pudo leer {}", path.display()))?;
            let answer = client.upload_project_picture(&project.id, bytes).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            println!(
                "  {} {} {}",
                theme::CHECK.style(theme::success()),
                project.name.style(theme::strong()),
                "tiene foto nueva".style(theme::muted()),
            );
        }
        PictureChange::Find => {
            let answer = client.find_project_picture(&project.id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            let search = answer.body;
            match (search.outcome.as_str(), search.image) {
                ("found", Some(image)) => println!(
                    "  {} {} {}",
                    theme::CHECK.style(theme::success()),
                    project.name.style(theme::strong()),
                    picture_words(&image.source, image.origin.as_deref()).style(theme::muted()),
                ),
                ("nothing", _) => println!(
                    "  {} {}",
                    "No hay logo, icono ni favicon en".style(theme::muted()),
                    search.searched.join(", ").style(theme::strong()),
                ),
                ("no-repository", _) => println!(
                    "  {}",
                    "Ningún servicio del proyecto sale de un repositorio de GitHub."
                        .style(theme::muted()),
                ),
                _ => println!(
                    "  {}",
                    "Esta instancia no tiene la GitHub App. Sube la foto con `--file`."
                        .style(theme::muted()),
                ),
            }
        }
        PictureChange::Remove => {
            let answer = client.remove_project_picture(&project.id).await?;
            if format.answered_in_json(&answer.raw) {
                return Ok(());
            }
            println!(
                "  {} {} {}",
                theme::CHECK.style(theme::success()),
                project.name.style(theme::strong()),
                "ya no tiene foto".style(theme::muted()),
            );
        }
    }

    Ok(())
}

pub enum NotesChange {
    Show,
    Set(String),
    Clear,
}

pub fn notes_byline(notes: &ProjectNotes) -> Option<String> {
    let author = notes.updated_by.as_ref()?;
    let name = author.name.as_deref().unwrap_or(&author.id);
    Some(match notes.updated_at.as_deref() {
        Some(at) => format!("última edición de {name}, {}", at.get(..10).unwrap_or(at)),
        None => format!("última edición de {name}"),
    })
}

fn read_notes_source(source: &str) -> Result<String> {
    if source == "-" {
        let mut text = String::new();
        std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)
            .context("no se pudieron leer las notas de la entrada estándar")?;
        return Ok(text);
    }
    std::fs::read_to_string(source).with_context(|| format!("no se pudo leer {source}"))
}

pub async fn project_notes(
    client: &ApiClient,
    project_reference: &str,
    change: NotesChange,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;

    let answer = match change {
        NotesChange::Show => client.project_notes(&project.id).await?,
        NotesChange::Set(source) => {
            let text = read_notes_source(&source)?;
            client.write_project_notes(&project.id, &text).await?
        }
        NotesChange::Clear => client.write_project_notes(&project.id, "").await?,
    };

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let notes = answer.body.notes;
    if notes.body.is_empty() {
        println!(
            "  {} {}",
            project.name.style(theme::strong()),
            "no tiene notas".style(theme::muted()),
        );
        return Ok(());
    }

    println!();
    for line in sanitise::plain(&notes.body).lines() {
        println!("  {line}");
    }
    if let Some(byline) = notes_byline(&notes) {
        println!();
        println!("  {}", byline.style(theme::muted()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use fundaia_contract::notes::NotesAuthor;

    #[test]
    fn it_should_say_who_last_edited_the_notes_and_when() {
        let notes = ProjectNotes {
            body: "Hola".to_owned(),
            updated_at: Some("2026-10-19T10:00:00.000Z".to_owned()),
            updated_by: Some(NotesAuthor {
                id: "usr_1".to_owned(),
                name: Some("Ana".to_owned()),
            }),
        };
        assert_eq!(
            notes_byline(&notes).as_deref(),
            Some("última edición de Ana, 2026-10-19")
        );
    }

    #[test]
    fn it_should_have_no_byline_for_notes_nobody_wrote() {
        let notes = ProjectNotes {
            body: String::new(),
            updated_at: None,
            updated_by: None,
        };
        assert_eq!(notes_byline(&notes), None);
    }

    #[test]
    fn it_should_say_a_picture_was_uploaded_by_hand() {
        assert_eq!(picture_words("upload", None), "subida a mano");
    }

    #[test]
    fn it_should_say_where_a_found_picture_came_from() {
        assert_eq!(
            picture_words("repository", Some("acme/web:public/logo.svg")),
            "sacada de acme/web:public/logo.svg"
        );
    }

    fn capacity_from(used_memory_mb: Option<u64>) -> Capacity {
        Capacity {
            total_memory_mb: 12_288,
            used_memory_mb,
            reserved_memory_mb: 2048,
            committed_memory_mb: 10_240,
            available_memory_mb: 8192,
            ports_in_use: 4,
            ports_total: 1000,
            remaining_at_default_size: 16,
            running_low: false,
        }
    }

    #[test]
    fn it_should_say_what_is_in_use_when_the_server_reports_it() {
        assert!(capacity_detail(&capacity_from(Some(2048))).contains("2048 en uso"));
    }

    #[test]
    fn it_should_not_call_a_reservation_use_on_a_server_that_counts_reservations() {
        assert!(!capacity_detail(&capacity_from(None)).contains("en uso"));
    }
}
