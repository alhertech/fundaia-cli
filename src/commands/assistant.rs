use std::io::{BufRead, IsTerminal, Write};

use anyhow::{Context, Result};
use owo_colors::OwoColorize;

use self::cli::{AskArgs, SearchArgs};
use crate::api::client::{ApiClient, AssistantEvent};
use crate::api::models::{AssistantProposal, AssistantStep};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{number, sanitise, theme, time};

pub mod cli;

#[derive(Default)]
pub struct Turn {
    pub status: Option<String>,
    pub proposal: Option<AssistantProposal>,
    pub cost_micros: i64,
    pub failure: Option<String>,
    printed_text: bool,
    after_tool: bool,
}

impl Turn {
    pub fn absorb(&mut self, event: AssistantEvent, format: Format) {
        match event {
            AssistantEvent::Text(delta) => {
                if !format.is_json() {
                    if self.after_tool && self.printed_text {
                        print!("\n\n");
                    }
                    print!("{}", sanitise::plain(&delta));
                    let _ = std::io::stdout().flush();
                }
                self.printed_text = true;
                self.after_tool = false;
            }
            AssistantEvent::Tool(step) => {
                self.after_tool = true;
                if let Some(line) = step_line(&step) {
                    if !format.is_json() {
                        if self.printed_text {
                            println!();
                            self.printed_text = false;
                        }
                        eprintln!("{line}");
                    }
                }
            }
            AssistantEvent::Proposal(proposal) => self.proposal = Some(proposal),
            AssistantEvent::Usage(usage) => self.cost_micros += usage.cost_micros,
            AssistantEvent::Failed { message, .. } => self.failure = Some(message),
            AssistantEvent::Done { status } => self.status = Some(status),
            AssistantEvent::Conversation(_) => {}
        }
    }

    pub fn awaiting(&self) -> Option<&AssistantProposal> {
        if self.status.as_deref() != Some("awaiting") {
            return None;
        }
        self.proposal
            .as_ref()
            .filter(|proposal| proposal.status == "pending")
    }

    fn continue_after_decision(&mut self) {
        self.status = None;
        self.proposal = None;
        self.after_tool = true;
    }
}

pub fn step_line(step: &AssistantStep) -> Option<String> {
    let label = sanitise::plain(&step.label);
    let (mark, style) = match step.status.as_str() {
        "running" => return None,
        "done" | "confirmed" => ("✓", theme::success()),
        "proposed" => ("?", theme::warning()),
        "dismissed" => (theme::SKIP, theme::muted()),
        _ => ("✗", theme::danger()),
    };
    Some(format!(
        "  {} {}",
        mark.style(style),
        label.style(theme::muted())
    ))
}

pub fn is_yes(answer: &str) -> bool {
    matches!(
        answer.trim().to_lowercase().as_str(),
        "s" | "si" | "sí" | "y" | "yes"
    )
}

pub fn euros(micros: i64) -> String {
    let value = micros.max(0) as f64 / 1_000_000.0;
    if micros <= 0 {
        "0 €".to_owned()
    } else if value < 0.01 {
        format!("{} €", number::decimal(value, 4))
    } else {
        format!("{} €", number::decimal(value, 2))
    }
}

fn status_note(status: Option<&str>) -> Option<&'static str> {
    match status {
        Some("stopped") => Some("Respuesta detenida."),
        Some("refused") => Some("Claude no ha querido responder a esto."),
        Some("truncated") => Some("La respuesta se cortó por larga."),
        _ => None,
    }
}

async fn conversation_for(client: &ApiClient, args: &AskArgs) -> Result<String> {
    if let Some(id) = args.conversation.as_deref() {
        return Ok(id.to_owned());
    }
    let project = match args.project.as_deref() {
        Some(reference) => Some(client.find_project(reference).await?),
        None => None,
    };
    let service = match (&project, args.service.as_deref()) {
        (Some(project), Some(reference)) => {
            Some(client.find_service(&project.id, reference).await?)
        }
        (None, Some(_)) => {
            return Err(Refused::invalid(
                "--service necesita --project, porque el servicio es de un proyecto",
            )
            .into())
        }
        _ => None,
    };
    let conversation = client
        .start_conversation(
            project.as_ref().map(|one| one.id.as_str()),
            service.as_ref().map(|one| one.id.as_str()),
        )
        .await?;
    Ok(conversation.id)
}

fn ask_to_confirm(proposal: &AssistantProposal) -> Result<bool> {
    eprint!(
        "\n  {} {}\n  Se ejecuta en tu nombre. ¿Confirmar? [s/N] ",
        "¿".style(theme::warning()),
        sanitise::plain(&proposal.description).style(theme::strong())
    );
    let _ = std::io::stderr().flush();
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .context("no se pudo leer la respuesta")?;
    Ok(is_yes(&line))
}

async fn ask(client: &ApiClient, args: &AskArgs, format: Format) -> Result<()> {
    let question = args
        .question
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| {
            Refused::invalid(
                "escribe la pregunta entre comillas, como en fundaia ask \"¿por qué falla api?\"",
            )
        })?;
    let conversation_id = conversation_for(client, args).await?;
    let interactive = !format.is_json() && std::io::stdin().is_terminal();

    let mut turn = Turn::default();
    client
        .ask_assistant(&conversation_id, question, |event| {
            turn.absorb(event, format)
        })
        .await?;

    while let Some(proposal) = turn.awaiting().cloned() {
        if !interactive {
            if !format.is_json() {
                println!();
                eprintln!(
                    "\n  {} {}\n  Pendiente de confirmar. Hazlo desde una terminal interactiva o en la web.",
                    "¿".style(theme::warning()),
                    sanitise::plain(&proposal.description).style(theme::strong())
                );
            }
            break;
        }
        let confirm = ask_to_confirm(&proposal)?;
        turn.continue_after_decision();
        client
            .decide_proposal(&conversation_id, &proposal.id, confirm, |event| {
                turn.absorb(event, format)
            })
            .await?;
    }

    if format.is_json() {
        let detail = client.assistant_conversation(&conversation_id).await?;
        let message = detail
            .raw
            .get("messages")
            .and_then(|messages| messages.as_array())
            .and_then(|messages| messages.last())
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        format.emit(&serde_json::json!({
            "conversation": detail.raw.get("conversation").cloned().unwrap_or(serde_json::Value::Null),
            "message": message,
        }));
    } else {
        println!();
        let mut footer = vec![euros(turn.cost_micros)];
        if let Some(note) = status_note(turn.status.as_deref()) {
            footer.push(note.to_owned());
        }
        eprintln!(
            "\n  {}\n  {}",
            footer.join(", ").style(theme::muted()),
            format!("Para seguir, usa fundaia ask \"…\" --conversation {conversation_id}")
                .style(theme::muted())
        );
    }

    match turn.failure {
        Some(message) => Err(Refused::upstream(message).into()),
        None => Ok(()),
    }
}

async fn list(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.assistant_conversations().await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let mut table = Table::new(&["conversación", "actualizada", "id"]);
    for conversation in &answer.body.conversations {
        table.push(vec![
            Cell::styled(&conversation.title, theme::strong()),
            Cell::styled(time::when(&conversation.updated_at), theme::muted()),
            Cell::styled(&conversation.id, theme::muted()),
        ]);
    }
    table.print_or("Aún no hay conversaciones. fundaia ask \"¿qué necesita atención?\"");
    Ok(())
}

pub async fn search(client: &ApiClient, args: &SearchArgs, format: Format) -> Result<()> {
    let answer = client.search(&args.query, &args.kind, args.limit).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    if answer.body.groups.is_empty() {
        println!(
            "Nada coincide con \"{}\" en los proyectos que ves.",
            sanitise::plain(args.query.trim())
        );
        return Ok(());
    }

    for (index, group) in answer.body.groups.iter().enumerate() {
        if index > 0 {
            println!();
        }
        println!("{}", sanitise::plain(&group.label).style(theme::strong()));
        let mut table = Table::new(&["", "", ""]);
        for hit in &group.results {
            table.push(vec![
                Cell::styled(&hit.title, theme::accent()),
                Cell::styled(&hit.subtitle, theme::muted()),
                Cell::styled(&hit.href, theme::muted()),
            ]);
        }
        table.print();
    }
    Ok(())
}

pub async fn answer(client: &ApiClient, args: &AskArgs, format: Format) -> Result<()> {
    if args.list {
        list(client, format).await
    } else {
        ask(client, args, format).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(status: &str) -> AssistantStep {
        AssistantStep {
            id: "tu_1".to_owned(),
            tool: "read_logs".to_owned(),
            title: "Logs".to_owned(),
            label: "Logs · api".to_owned(),
            effect: "reads".to_owned(),
            status: status.to_owned(),
            detail: None,
        }
    }

    fn proposal(status: &str) -> AssistantProposal {
        AssistantProposal {
            id: "apr_1".to_owned(),
            tool: "redeploy_service".to_owned(),
            title: "Redesplegar".to_owned(),
            description: "Redesplegar api".to_owned(),
            effect: "starts".to_owned(),
            input: serde_json::json!({}),
            status: status.to_owned(),
            outcome: None,
        }
    }

    #[test]
    fn it_should_not_print_a_step_still_running() {
        assert_eq!(step_line(&step("running")), None);
    }

    #[test]
    fn it_should_print_a_finished_step_with_its_label() {
        assert!(theme::silenced(|| step_line(&step("done")))
            .is_some_and(|line| line.contains("Logs · api")));
    }

    #[test]
    fn it_should_read_si_as_yes() {
        assert!(is_yes(" Sí\n"));
    }

    #[test]
    fn it_should_read_an_empty_answer_as_no() {
        assert!(!is_yes("\n"));
    }

    #[test]
    fn it_should_show_cents_with_two_decimals() {
        assert_eq!(euros(34_000), "0,03 €");
    }

    #[test]
    fn it_should_show_a_tiny_cost_with_four_decimals() {
        assert_eq!(euros(1_200), "0,0012 €");
    }

    #[test]
    fn it_should_wait_for_a_pending_proposal() {
        let mut turn = Turn::default();
        turn.absorb(
            AssistantEvent::Proposal(proposal("pending")),
            Format::Json(None),
        );
        turn.absorb(
            AssistantEvent::Done {
                status: "awaiting".to_owned(),
            },
            Format::Json(None),
        );
        assert_eq!(turn.awaiting().map(|one| one.id.as_str()), Some("apr_1"));
    }

    #[test]
    fn it_should_not_wait_for_a_proposal_already_decided() {
        let mut turn = Turn::default();
        turn.absorb(
            AssistantEvent::Proposal(proposal("confirmed")),
            Format::Json(None),
        );
        turn.absorb(
            AssistantEvent::Done {
                status: "answered".to_owned(),
            },
            Format::Json(None),
        );
        assert_eq!(turn.awaiting(), None);
    }

    #[test]
    fn it_should_add_up_what_each_reply_cost() {
        let mut turn = Turn::default();
        for _ in 0..2 {
            turn.absorb(
                AssistantEvent::Usage(crate::api::models::AssistantUsage {
                    cost_micros: 1_500,
                    ..Default::default()
                }),
                Format::Json(None),
            );
        }
        assert_eq!(turn.cost_micros, 3_000);
    }
}
