use std::io::Read;

use anyhow::Result;

use crate::api::client::ApiClient;
use crate::api::models::{Project, TeamPerson};
use crate::exit::Refused;

pub async fn project_for(client: &ApiClient, reference: Option<&str>) -> Result<Project> {
    if let Some(reference) = reference {
        return client.find_project(reference).await;
    }
    only_project(client.projects().await?)
}

pub fn only_project(mut projects: Vec<Project>) -> Result<Project> {
    if projects.len() == 1 {
        return Ok(projects.remove(0));
    }
    if projects.is_empty() {
        return Err(Refused::not_found("no ves ningún proyecto todavía").into());
    }
    let names: Vec<&str> = projects
        .iter()
        .map(|project| project.slug.as_str())
        .collect();
    Err(Refused::invalid(format!(
        "di de qué proyecto con --project, entre {}",
        names.join(", ")
    ))
    .into())
}

pub fn text_of(words: &[String]) -> Result<String> {
    let text = if words.len() == 1 && words[0] == "-" {
        let mut read = String::new();
        std::io::stdin().read_to_string(&mut read)?;
        read
    } else {
        words.join(" ")
    };
    if text.trim().is_empty() {
        return Err(Refused::invalid(
            "falta el texto. Escríbelo detrás, o pasa - para leerlo de la entrada estándar",
        )
        .into());
    }
    Ok(text.trim_end().to_owned())
}

pub fn body_from(given: Option<&str>) -> Result<Option<String>> {
    match given {
        Some("-") => text_of(&["-".to_owned()]).map(Some),
        other => Ok(other.map(str::to_owned)),
    }
}

pub fn person_name(person: &TeamPerson) -> &str {
    if person.display_name.trim().is_empty() {
        &person.id
    } else {
        &person.display_name
    }
}

pub fn counted(count: u32, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

pub fn address(client: &ApiClient, path: &str) -> String {
    format!("{}{path}", client.base().trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(slug: &str) -> Project {
        Project {
            id: format!("prj_{slug}"),
            slug: slug.to_owned(),
            name: slug.to_owned(),
            favorite: false,
            environment_name: String::new(),
            service_count: 0,
            online_count: 0,
            services: Vec::new(),
        }
    }

    #[test]
    fn it_should_take_the_only_project_there_is_when_none_is_named() {
        assert_eq!(
            only_project(vec![project("tienda")]).unwrap().slug,
            "tienda"
        );
    }

    #[test]
    fn it_should_refuse_to_guess_between_several_projects() {
        assert!(only_project(vec![project("tienda"), project("blog")]).is_err());
    }

    #[test]
    fn it_should_join_the_words_of_a_message() {
        assert_eq!(
            text_of(&["hola".to_owned(), "equipo".to_owned()]).unwrap(),
            "hola equipo"
        );
    }

    #[test]
    fn it_should_refuse_an_empty_message() {
        assert!(text_of(&["  ".to_owned()]).is_err());
    }

    #[test]
    fn it_should_say_one_thing_in_the_singular() {
        assert_eq!(counted(1, "abierta", "abiertas"), "1 abierta");
    }

    #[test]
    fn it_should_name_a_person_without_a_name_by_their_id() {
        let person = TeamPerson {
            id: "usr_9".to_owned(),
            ..TeamPerson::default()
        };
        assert_eq!(person_name(&person), "usr_9");
    }
}
