use anyhow::Result;
use owo_colors::{OwoColorize, Style};
use serde_json::{Map, Value};

use crate::api::client::{ApiClient, BoardFilter};
use crate::api::models::{Board, BoardCard, BoardSummary, CardEvent};
use crate::commands::team::{counted, person_name, project_for, text_of};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::{markdown, sanitise, theme, time};

pub mod cli;

const COLUMNS: &[(&str, &str, &[&str])] = &[
    (
        "todo",
        "Por hacer",
        &["por-hacer", "por hacer", "porhacer", "pendiente"],
    ),
    ("doing", "En curso", &["en-curso", "en curso", "curso"]),
    (
        "review",
        "En revisión",
        &[
            "revision",
            "revisión",
            "en-revision",
            "en-revisión",
            "en revisión",
            "en revision",
        ],
    ),
    ("done", "Hecho", &["hecho", "hecha", "terminado"]),
];

const PRIORITIES: &[(&str, &str, &[&str])] = &[
    ("low", "Baja", &["baja"]),
    ("normal", "Normal", &[]),
    ("high", "Alta", &["alta"]),
    ("urgent", "Urgente", &["urgente"]),
];

#[derive(Default)]
pub struct CardDraft<'a> {
    pub title: String,
    pub body: Option<&'a str>,
    pub column: Option<&'static str>,
    pub priority: Option<&'static str>,
    pub assignee: Option<&'a str>,
    pub service: Option<&'a str>,
    pub labels: Option<&'a [String]>,
    pub due: Option<&'a str>,
    pub message: Option<&'a str>,
}

#[derive(Default)]
pub struct CardChange<'a> {
    pub title: Option<&'a str>,
    pub body: Option<&'a str>,
    pub column: Option<&'static str>,
    pub position: Option<u32>,
    pub priority: Option<&'static str>,
    pub assignee: Option<&'a str>,
    pub service: Option<&'a str>,
    pub labels: Option<&'a [String]>,
    pub due: Option<&'a str>,
    pub archived: Option<bool>,
}

fn key_among(
    choices: &'static [(&'static str, &'static str, &'static [&'static str])],
    given: &str,
    what: &str,
) -> Result<&'static str> {
    let wanted = given.trim().to_lowercase();
    choices
        .iter()
        .find(|(key, name, aliases)| {
            *key == wanted || name.to_lowercase() == wanted || aliases.contains(&wanted.as_str())
        })
        .map(|(key, _, _)| *key)
        .ok_or_else(|| {
            let known: Vec<String> = choices
                .iter()
                .map(|(key, name, _)| format!("{key} ({name})"))
                .collect();
            Refused::invalid(format!(
                "no hay {what} \"{given}\". Las que hay son {}",
                known.join(", ")
            ))
            .into()
        })
}

pub fn column_key(given: &str) -> Result<&'static str> {
    key_among(COLUMNS, given, "columna")
}

pub fn priority_key(given: &str) -> Result<&'static str> {
    key_among(PRIORITIES, given, "prioridad")
}

fn name_in(choices: &[(&'static str, &'static str, &[&str])], key: &str) -> String {
    choices
        .iter()
        .find(|(known, _, _)| *known == key)
        .map_or_else(|| key.to_owned(), |(_, name, _)| (*name).to_owned())
}

pub fn column_name(key: &str) -> String {
    name_in(COLUMNS, key)
}

pub fn priority_name(key: &str) -> String {
    name_in(PRIORITIES, key)
}

pub fn card_reference(given: &str) -> String {
    let trimmed = given.trim().trim_start_matches('#');
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return format!("T-{trimmed}");
    }
    match trimmed
        .strip_prefix("t-")
        .or_else(|| trimmed.strip_prefix("T-"))
    {
        Some(number) => format!("T-{number}"),
        None => trimmed.to_owned(),
    }
}

fn priority_mark(priority: &str) -> (&'static str, Style) {
    match priority {
        "urgent" => ("‼", theme::danger()),
        "high" => ("↑", theme::warning()),
        "low" => ("↓", theme::muted()),
        _ => (" ", theme::muted()),
    }
}

fn due_words(card: &BoardCard) -> Option<String> {
    let due = card.due.as_deref().filter(|due| !due.is_empty())?;
    let words = if card.overdue && card.column != "done" {
        format!("venció el {due}")
            .style(theme::danger())
            .to_string()
    } else if card.due_soon && card.column != "done" {
        format!("vence el {due}")
            .style(theme::warning())
            .to_string()
    } else {
        format!("vence el {due}").style(theme::muted()).to_string()
    };
    Some(words)
}

fn card_line(card: &BoardCard) -> String {
    let (mark, style) = priority_mark(&card.priority);
    let mut tail = Vec::new();
    if let Some(person) = &card.assignee {
        tail.push(
            sanitise::plain(person_name(person))
                .style(theme::info())
                .to_string(),
        );
    }
    if let Some(service) = &card.service {
        tail.push(
            sanitise::plain(&service.name)
                .style(theme::muted())
                .to_string(),
        );
    }
    if !card.labels.is_empty() {
        let labels: Vec<String> = card
            .labels
            .iter()
            .map(|label| format!("#{}", sanitise::plain(label)))
            .collect();
        tail.push(labels.join(" ").style(theme::accent()).to_string());
    }
    if let Some(due) = due_words(card) {
        tail.push(due);
    }
    let mut line = format!(
        "    {:<6} {} {}",
        card.reference.style(theme::muted()),
        mark.style(style),
        sanitise::plain(&card.title),
    );
    if !tail.is_empty() {
        line.push_str("  ");
        line.push_str(&tail.join(", "));
    }
    line
}

pub fn summary_line(summary: &BoardSummary) -> String {
    let mut parts = vec![counted(summary.open, "abierta", "abiertas")];
    let extras = [
        (summary.overdue, "vencida", "vencidas"),
        (summary.due_soon, "vence pronto", "vencen pronto"),
        (summary.urgent, "urgente", "urgentes"),
        (summary.unassigned, "sin asignar", "sin asignar"),
        (
            summary.done_this_week,
            "hecha esta semana",
            "hechas esta semana",
        ),
        (
            summary.closed_by_deployments,
            "cerrada por un despliegue",
            "cerradas por despliegues",
        ),
    ];
    for (count, one, many) in extras {
        if count > 0 {
            parts.push(counted(count, one, many));
        }
    }
    parts.join(", ")
}

pub fn board_listing(board: &Board) -> Vec<String> {
    let mut lines = Vec::new();
    for column in &board.columns {
        lines.push(String::new());
        let name = if column.name.is_empty() {
            column_name(&column.key)
        } else {
            sanitise::plain(&column.name)
        };
        lines.push(format!(
            "  {} {}",
            name.style(theme::strong()),
            column.total.to_string().style(theme::muted()),
        ));
        if column.cards.is_empty() {
            lines.push(format!("    {}", "vacía".style(theme::muted())));
        }
        for card in &column.cards {
            lines.push(card_line(card));
        }
        let shown = u32::try_from(column.cards.len()).unwrap_or(u32::MAX);
        if column.total > shown {
            lines.push(format!(
                "    {}",
                format!("y {} más", column.total - shown).style(theme::muted())
            ));
        }
    }
    lines.push(String::new());
    let mut summary = summary_line(&board.summary);
    if board.filtered {
        summary.push_str(", filtrado");
    }
    lines.push(format!("  {}", summary.style(theme::muted())));
    lines
}

fn blank_as_null(value: &str) -> Value {
    if value.trim().is_empty() {
        Value::Null
    } else {
        value.into()
    }
}

fn labels_value(labels: &[String]) -> Value {
    labels
        .iter()
        .map(|label| label.trim())
        .filter(|label| !label.is_empty())
        .map(Value::from)
        .collect::<Vec<_>>()
        .into()
}

pub fn card_draft_body(draft: &CardDraft<'_>) -> Value {
    let mut body = Map::new();
    body.insert("title".into(), draft.title.clone().into());
    if let Some(text) = draft.body {
        body.insert("body".into(), text.into());
    }
    if let Some(column) = draft.column {
        body.insert("column".into(), column.into());
    }
    if let Some(priority) = draft.priority {
        body.insert("priority".into(), priority.into());
    }
    for (key, value) in [
        ("assignee", draft.assignee),
        ("service", draft.service),
        ("due", draft.due),
    ] {
        if let Some(value) = value.filter(|value| !value.trim().is_empty()) {
            body.insert(key.into(), value.into());
        }
    }
    if let Some(labels) = draft.labels {
        body.insert("labels".into(), labels_value(labels));
    }
    if let Some(message) = draft.message {
        body.insert(
            "messageId".into(),
            crate::commands::chat::message_id_in(message).into(),
        );
    }
    Value::Object(body)
}

pub fn card_change_body(change: &CardChange<'_>) -> Value {
    let mut body = Map::new();
    if let Some(title) = change.title {
        body.insert("title".into(), title.into());
    }
    if let Some(text) = change.body {
        body.insert("body".into(), text.into());
    }
    if let Some(column) = change.column {
        body.insert("column".into(), column.into());
    }
    if let Some(position) = change.position {
        body.insert("position".into(), position.into());
    }
    if let Some(priority) = change.priority {
        body.insert("priority".into(), priority.into());
    }
    for (key, value) in [
        ("assignee", change.assignee),
        ("service", change.service),
        ("due", change.due),
    ] {
        if let Some(value) = value {
            body.insert(key.into(), blank_as_null(value));
        }
    }
    if let Some(labels) = change.labels {
        body.insert("labels".into(), labels_value(labels));
    }
    if let Some(archived) = change.archived {
        body.insert("archived".into(), archived.into());
    }
    Value::Object(body)
}

fn card_facts(card: &BoardCard) -> String {
    let mut facts = vec![column_name(&card.column), priority_name(&card.priority)];
    facts.push(card.assignee.as_ref().map_or_else(
        || "sin asignar".to_owned(),
        |person| sanitise::plain(person_name(person)),
    ));
    if let Some(service) = &card.service {
        facts.push(sanitise::plain(&service.name));
    }
    if !card.labels.is_empty() {
        let labels: Vec<String> = card
            .labels
            .iter()
            .map(|label| format!("#{}", sanitise::plain(label)))
            .collect();
        facts.push(labels.join(" "));
    }
    if let Some(due) = card.due.as_deref().filter(|due| !due.is_empty()) {
        facts.push(if card.overdue && card.column != "done" {
            format!("venció el {due}")
        } else {
            format!("vence el {due}")
        });
    }
    if card.archived {
        facts.push("archivada".to_owned());
    }
    facts.join(", ")
}

pub fn event_lines(event: &CardEvent) -> Vec<String> {
    let mut lines = vec![format!(
        "  {:<14} {}",
        time::when(&event.at).style(theme::muted()),
        sanitise::plain(&event.sentence),
    )];
    if let Some(body) = event.body.as_deref().filter(|body| !body.trim().is_empty()) {
        for line in markdown::body(&sanitise::plain(body)).lines() {
            if line.is_empty() {
                lines.push(String::new());
            } else {
                lines.push(format!("{:<15}{line}", ""));
            }
        }
    }
    lines
}

fn print_card_changed(client: &ApiClient, verb: &str, card: &BoardCard) {
    println!(
        "  {} {} {}, {}",
        theme::CHECK.style(theme::success()),
        card.reference.style(theme::strong()),
        sanitise::plain(&card.title),
        format!("{verb} {}", column_name(&card.column)).style(theme::muted()),
    );
    println!("  {}", client.address(&card.path).style(theme::muted()));
}

pub async fn list(
    client: &ApiClient,
    project: Option<&str>,
    filter: &BoardFilter<'_>,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client.board(&project.id, filter).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    for line in board_listing(&answer.body) {
        println!("{line}");
    }
    Ok(())
}

pub async fn show(
    client: &ApiClient,
    project: Option<&str>,
    card: &str,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client
        .board_card(&project.id, &card_reference(card))
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let view = &answer.body;
    let card = &view.card;
    println!();
    println!(
        "  {}  {}",
        card.reference.style(theme::muted()),
        sanitise::plain(&card.title).style(theme::strong()),
    );
    println!("  {}", card_facts(card));
    println!("  {}", client.address(&card.path).style(theme::muted()));
    if let Some(body) = card.body.as_deref().filter(|body| !body.trim().is_empty()) {
        println!();
        println!("{}", markdown::body(&sanitise::plain(body)));
    }
    if !view.events.is_empty() {
        println!();
        println!("  {}", "Historia".style(theme::strong()));
        for event in &view.events {
            for line in event_lines(event) {
                println!("{line}");
            }
        }
    }
    println!();
    Ok(())
}

pub async fn add(
    client: &ApiClient,
    project: Option<&str>,
    draft: &CardDraft<'_>,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client
        .create_card(&project.id, &card_draft_body(draft))
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_card_changed(client, "creada en", &answer.body.card);
    Ok(())
}

pub async fn change(
    client: &ApiClient,
    project: Option<&str>,
    card: &str,
    change: &CardChange<'_>,
    format: Format,
) -> Result<()> {
    let body = card_change_body(change);
    if body.as_object().is_none_or(Map::is_empty) {
        return Err(Refused::invalid(
            "nada que cambiar. Usa --title, --body, --priority, --assignee, --service, --label o --due",
        )
        .into());
    }
    let project = project_for(client, project).await?;
    let answer = client
        .change_card(&project.id, &card_reference(card), &body)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let verb = match change.archived {
        Some(false) => "recuperada en",
        _ if change.column.is_some() => "movida a",
        _ => "cambiada; está en",
    };
    print_card_changed(client, verb, &answer.body.card);
    Ok(())
}

pub async fn archive(
    client: &ApiClient,
    project: Option<&str>,
    card: &str,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client
        .archive_card(&project.id, &card_reference(card))
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_card_changed(client, "archivada, estaba en", &answer.body.card);
    Ok(())
}

pub async fn comment(
    client: &ApiClient,
    project: Option<&str>,
    card: &str,
    words: &[String],
    format: Format,
) -> Result<()> {
    let text = text_of(words)?;
    let project = project_for(client, project).await?;
    let answer = client
        .comment_card(&project.id, &card_reference(card), &text)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let card = &answer.body.card;
    println!(
        "  {} comentado en {} ({})",
        theme::CHECK.style(theme::success()),
        card.reference.style(theme::strong()),
        counted(card.comment_count, "comentario", "comentarios").style(theme::muted()),
    );
    Ok(())
}

pub async fn archived(client: &ApiClient, project: Option<&str>, format: Format) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client.archived_cards(&project.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let cards = &answer.body.cards;
    if cards.is_empty() {
        println!("  {} no tiene tarjetas archivadas.", project.name);
        return Ok(());
    }
    println!();
    for card in cards {
        println!("{}", card_line(card));
    }
    println!();
    println!(
        "  {}",
        "fundaia board restore T-n la devuelve al tablero".style(theme::muted())
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::BoardCardView;

    const BOARD: &str = r#"{
        "projectId": "prj_1",
        "columns": [
            { "key": "todo", "name": "Por hacer", "description": "Lo decidido.", "total": 0, "cards": [] },
            { "key": "doing", "name": "En curso", "description": "Ahora mismo.", "total": 1, "cards": [
                { "id": "crd_1", "number": 1, "reference": "T-1", "title": "Login con passkeys",
                  "body": "Hola @usr_1, mira T-1", "column": "doing", "position": 0, "priority": "high",
                  "assignee": { "id": "usr_1", "displayName": "Ana", "githubLogin": "ana-garcia", "avatarUrl": null },
                  "service": null, "labels": ["auth"], "due": "2026-08-01", "overdue": false, "dueSoon": true,
                  "commentCount": 1, "sourceMessageId": "msg_1", "closedByDeploymentId": null,
                  "createdBy": { "id": "usr_1", "displayName": "Ana", "githubLogin": "ana-garcia", "avatarUrl": null },
                  "createdAt": "2026-07-30T10:00:00.000Z", "updatedAt": "2026-07-30T10:00:00.000Z",
                  "completedAt": null, "archived": false, "archivedAt": null, "path": "/p/prj_1/tablero/T-1" } ] },
            { "key": "review", "name": "En revisión", "description": "Por comprobar.", "total": 0, "cards": [] },
            { "key": "done", "name": "Hecho", "description": "Terminado.", "total": 31, "cards": [] }
        ],
        "summary": { "open": 1, "overdue": 0, "dueSoon": 1, "urgent": 0, "unassigned": 0, "doneThisWeek": 0,
            "closedByDeployments": 0,
            "byAssignee": [ { "person": { "id": "usr_1", "displayName": "Ana" }, "open": 1 } ],
            "labels": ["auth"] },
        "filtered": false,
        "priorities": [ { "key": "low", "name": "Baja" }, { "key": "urgent", "name": "Urgente" } ],
        "members": [], "services": []
    }"#;

    const CARD: &str = r#"{
        "card": { "id": "crd_1", "number": 1, "reference": "T-1", "title": "Login con passkeys",
            "column": "doing", "priority": "high", "labels": ["auth"], "commentCount": 1,
            "path": "/p/prj_1/tablero/T-1" },
        "events": [
            { "kind": "created", "actor": { "id": "usr_1", "displayName": "Ana" }, "actorKind": "person",
              "sentence": "Ana creó la tarjeta desde un mensaje del chat", "body": null, "deploymentId": null,
              "serviceEnvironmentId": null, "at": "2026-07-30T10:00:00.000Z" },
            { "kind": "commented", "actor": null, "actorKind": "person", "sentence": "Ana comentó",
              "body": "Empiezo", "at": "2026-07-30T10:00:00.000Z" },
            { "kind": "something-new", "sentence": "Fundaia hizo algo nuevo" }
        ]
    }"#;

    fn board() -> Board {
        serde_json::from_str(BOARD).expect("the board the server sends parses")
    }

    fn view() -> BoardCardView {
        serde_json::from_str(CARD).expect("the card the server sends parses")
    }

    #[test]
    fn it_should_take_a_column_by_its_key() {
        assert_eq!(column_key("review").unwrap(), "review");
    }

    #[test]
    fn it_should_take_a_column_by_its_spanish_slug() {
        assert_eq!(column_key("por-hacer").unwrap(), "todo");
    }

    #[test]
    fn it_should_take_a_column_by_its_spanish_name_in_any_case() {
        assert_eq!(column_key("En Curso").unwrap(), "doing");
    }

    #[test]
    fn it_should_take_review_without_its_accent() {
        assert_eq!(column_key("revision").unwrap(), "review");
    }

    #[test]
    fn it_should_take_done_in_spanish() {
        assert_eq!(column_key("hecho").unwrap(), "done");
    }

    #[test]
    fn it_should_refuse_a_column_that_does_not_exist() {
        assert!(column_key("bloqueado").is_err());
    }

    #[test]
    fn it_should_take_a_priority_in_spanish() {
        assert_eq!(priority_key("Urgente").unwrap(), "urgent");
    }

    #[test]
    fn it_should_name_a_card_by_its_number() {
        assert_eq!(card_reference("12"), "T-12");
    }

    #[test]
    fn it_should_name_a_card_written_with_a_hash() {
        assert_eq!(card_reference("#7"), "T-7");
    }

    #[test]
    fn it_should_name_a_card_written_in_lower_case() {
        assert_eq!(card_reference("t-3"), "T-3");
    }

    #[test]
    fn it_should_take_a_card_id_as_it_is() {
        assert_eq!(card_reference("crd_0abc"), "crd_0abc");
    }

    #[test]
    fn it_should_list_a_card_with_its_mark_assignee_labels_and_due_date() {
        let lines = theme::silenced(|| board_listing(&board()));
        assert!(lines.contains(
            &"    T-1    ↑ Login con passkeys  Ana, #auth, vence el 2026-08-01".to_owned()
        ));
    }

    #[test]
    fn it_should_head_each_column_with_its_name_and_total() {
        let lines = theme::silenced(|| board_listing(&board()));
        assert!(lines.contains(&"  En curso 1".to_owned()));
    }

    #[test]
    fn it_should_say_how_many_done_cards_it_left_out() {
        let lines = theme::silenced(|| board_listing(&board()));
        assert!(lines.contains(&"    y 31 más".to_owned()));
    }

    #[test]
    fn it_should_end_the_listing_with_the_summary() {
        let lines = theme::silenced(|| board_listing(&board()));
        assert_eq!(
            lines.last().map(String::as_str),
            Some("  1 abierta, 1 vence pronto")
        );
    }

    #[test]
    fn it_should_say_a_card_is_overdue() {
        let mut board = board();
        board.columns[1].cards[0].overdue = true;
        let line = theme::silenced(|| card_line(&board.columns[1].cards[0]));
        assert!(line.ends_with("venció el 2026-08-01"));
    }

    #[test]
    fn it_should_decode_a_card_s_timeline_with_kinds_it_does_not_know() {
        assert_eq!(view().events.len(), 3);
    }

    #[test]
    fn it_should_show_a_comment_under_its_sentence() {
        let lines = theme::silenced(|| event_lines(&view().events[1]));
        assert_eq!(lines[1].trim(), "Empiezo");
    }

    #[test]
    fn it_should_clear_the_assignee_given_as_empty() {
        let body = card_change_body(&CardChange {
            assignee: Some(""),
            ..CardChange::default()
        });
        assert_eq!(body, serde_json::json!({ "assignee": null }));
    }

    #[test]
    fn it_should_replace_the_labels_with_the_ones_given() {
        let labels = ["bug".to_owned(), String::new(), "web".to_owned()];
        let body = card_change_body(&CardChange {
            labels: Some(&labels),
            ..CardChange::default()
        });
        assert_eq!(body, serde_json::json!({ "labels": ["bug", "web"] }));
    }

    #[test]
    fn it_should_move_a_card_to_a_column_and_position() {
        let body = card_change_body(&CardChange {
            column: Some("done"),
            position: Some(0),
            ..CardChange::default()
        });
        assert_eq!(body, serde_json::json!({ "column": "done", "position": 0 }));
    }

    #[test]
    fn it_should_make_a_card_from_a_chat_message() {
        let body = card_draft_body(&CardDraft {
            title: "Arreglar el login".to_owned(),
            message: Some("msg_1"),
            ..CardDraft::default()
        });
        assert_eq!(
            body,
            serde_json::json!({ "title": "Arreglar el login", "messageId": "msg_1" })
        );
    }

    #[test]
    fn it_should_ask_for_every_filter_given() {
        let path = crate::api::client::board_path(
            "prj_1",
            &BoardFilter {
                assignee: Some("me"),
                label: Some("bug"),
                service: None,
                search: Some("login lento"),
            },
        );
        assert_eq!(
            path,
            "/api/infra/projects/prj%5F1/board?assignee=me&label=bug&q=login%20lento"
        );
    }
}
