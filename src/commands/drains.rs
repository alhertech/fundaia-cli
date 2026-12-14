use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::{ApiClient, DrainDraft};
use crate::api::models::{LogDrain, LogDrainDelivery};
use crate::commands::analytics::grouped;
use crate::exit;
use crate::output::Format;
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;
use crate::render::time;

pub const KINDS: [&str; 6] = ["http", "betterstack", "axiom", "datadog", "loki", "otlp"];

pub async fn list(client: &ApiClient, project_reference: &str, format: Format) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.log_drains(&project.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let mut table = Table::new(&[
        "envío",
        "destino",
        "lleva",
        "estado",
        "entregadas",
        "última",
    ]);
    for drain in &answer.body.drains {
        table.push(vec![
            Cell::styled(
                sanitise::plain(&drain.name),
                if drain.enabled {
                    theme::strong()
                } else {
                    theme::muted()
                },
            ),
            Cell::styled(
                format!(
                    "{}, {}",
                    sanitise::plain(&drain.kind_label),
                    sanitise::plain(&drain.endpoint_hint)
                ),
                theme::muted(),
            ),
            Cell::plain(scope_words(drain)),
            state_cell(drain),
            Cell::plain(grouped(drain.delivered_lines)),
            Cell::styled(last_delivery(drain), theme::muted()),
        ]);
    }

    table.print_or(format_args!(
        "`{}` no envía sus logs a ningún sitio. fundaia drains add {} --kind betterstack --token <token>",
        project.name, project.slug
    ));
    for drain in answer
        .body
        .drains
        .iter()
        .filter(|one| one.state == "failing")
    {
        if let Some(error) = &drain.last_error {
            println!(
                "  {} {} falló ({})",
                theme::CROSS.style(theme::danger()),
                sanitise::plain(&drain.name).style(theme::strong()),
                sanitise::plain(error),
            );
        }
    }
    Ok(())
}

pub async fn add(
    client: &ApiClient,
    project_reference: &str,
    draft: DrainDraft<'_>,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.create_log_drain(&project.id, &draft).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let drain = &answer.body.drain;
    println!();
    println!(
        "  {} {} envía sus logs a {} ({})",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&project.name).style(theme::strong()),
        sanitise::plain(&drain.name).style(theme::strong()),
        sanitise::plain(&drain.endpoint_hint).style(theme::muted()),
    );
    if let Some(hint) = &drain.secret_hint {
        println!(
            "  {} {}",
            "El secreto queda sellado; se muestra como".style(theme::muted()),
            hint
        );
    }
    println!(
        "  {}",
        format!(
            "fundaia drains test {} {}",
            project.slug,
            shell_word(&drain.name)
        )
        .style(theme::muted())
    );
    println!();
    Ok(())
}

pub async fn set(
    client: &ApiClient,
    project_reference: &str,
    drain: &str,
    draft: DrainDraft<'_>,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.update_log_drain(&project.id, drain, &draft).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let drain = &answer.body.drain;
    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&drain.name).style(theme::strong()),
        if drain.enabled {
            format!("lleva {}", scope_words(drain))
        } else {
            "en pausa".to_owned()
        }
        .style(theme::muted()),
    );
    Ok(())
}

pub async fn test(
    client: &ApiClient,
    project_reference: &str,
    drain: &str,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.test_log_drain(&project.id, drain).await?;
    let delivery = &answer.body.delivery;

    if !format.answered_in_json(&answer.raw) {
        if delivery.delivered {
            println!(
                "  {} {} {}{}",
                theme::CHECK.style(theme::success()),
                "Línea de prueba entregada a".style(theme::muted()),
                sanitise::plain(drain).style(theme::strong()),
                delivery
                    .status
                    .map_or(String::new(), |status| format!(" ({status})"))
                    .style(theme::muted()),
            );
        } else {
            println!(
                "  {} {}",
                theme::CROSS.style(theme::danger()),
                failure_sentence(delivery)
            );
        }
    }

    if delivery.delivered {
        Ok(())
    } else {
        Err(exit::Refused::upstream(failure_sentence(delivery)).into())
    }
}

pub async fn remove(
    client: &ApiClient,
    project_reference: &str,
    drain: &str,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    client.delete_log_drain(&project.id, drain).await?;

    if format.is_json() {
        crate::output::emit(&serde_json::json!({ "removed": drain }));
        return Ok(());
    }

    println!(
        "  {} {} ya no envía sus logs a {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&project.name).style(theme::strong()),
        sanitise::plain(drain).style(theme::strong()),
    );
    Ok(())
}

pub fn header_of(raw: &str) -> Result<(String, String), String> {
    let (name, value) = raw
        .split_once(':')
        .ok_or_else(|| format!("\"{raw}\" no es una cabecera. Escríbela como Nombre: valor"))?;
    let name = name.trim();
    if name.is_empty() {
        return Err(format!("\"{raw}\" no tiene nombre de cabecera"));
    }
    Ok((name.to_owned(), value.trim().to_owned()))
}

fn failure_sentence(delivery: &LogDrainDelivery) -> String {
    sanitise::plain(delivery.error.as_deref().unwrap_or("no llegó"))
}

fn scope_words(drain: &LogDrain) -> String {
    let services = if drain.services.is_empty() {
        "todos los servicios".to_owned()
    } else {
        drain
            .services
            .iter()
            .map(|one| sanitise::plain(&one.name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let environments = if drain.environments.is_empty() {
        String::new()
    } else {
        format!(
            " en {}",
            drain
                .environments
                .iter()
                .map(|one| sanitise::plain(&one.name))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let build = if drain.include_build { " + build" } else { "" };
    format!("{services}{environments}{build}")
}

fn state_cell(drain: &LogDrain) -> Cell {
    match drain.state.as_str() {
        "ok" => Cell::styled(format!("{} entrega", theme::CHECK), theme::success()),
        "failing" => Cell::styled(format!("{} falla", theme::CROSS), theme::danger()),
        "paused" => Cell::styled("en pausa", theme::muted()),
        _ => Cell::styled("sin líneas aún", theme::muted()),
    }
}

fn last_delivery(drain: &LogDrain) -> String {
    match &drain.last_delivered_at {
        None => "nunca".to_owned(),
        Some(at) => time::relative_time(at).unwrap_or_else(|| at.clone()),
    }
}

fn shell_word(name: &str) -> String {
    if name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
    {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_read_a_header_as_name_and_value() {
        assert_eq!(
            header_of("Authorization: Bearer abc"),
            Ok(("Authorization".to_owned(), "Bearer abc".to_owned()))
        );
    }

    #[test]
    fn it_should_refuse_a_header_without_a_colon() {
        assert!(header_of("Authorization").is_err());
    }

    #[test]
    fn it_should_quote_a_drain_name_with_a_space() {
        assert_eq!(shell_word("Better Stack"), "'Better Stack'");
    }
}
