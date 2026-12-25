use anyhow::{Context, Result};
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::ProjectNotes;
use crate::output::Format;
use crate::render::{sanitise, theme};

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
        return crate::input::everything("las notas");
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
}
