use anyhow::{Context, Result};
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::output::Format;
use crate::render::theme;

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

#[cfg(test)]
mod tests {
    use super::*;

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
}
