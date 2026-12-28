use anyhow::Result;
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use crate::api::client::{project_status_base, ApiClient, PLATFORM_STATUS_BASE};
use crate::api::models::{StatusIncident, StatusMaintenance};
use crate::commands::visibility::uptime_word;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

pub mod cli;

pub enum StatusTarget<'a> {
    Project(&'a str),
    Platform,
}

struct Resolved {
    base: String,
    hint: String,
}

async fn resolve(client: &ApiClient, target: &StatusTarget<'_>) -> Result<Resolved> {
    match target {
        StatusTarget::Project(reference) => {
            let project = client.find_project(reference).await?;
            Ok(Resolved {
                base: project_status_base(&project.id),
                hint: format!("status-page incident open {}", project.slug),
            })
        }
        StatusTarget::Platform => Ok(Resolved {
            base: PLATFORM_STATUS_BASE.to_owned(),
            hint: "platform-status incident open".to_owned(),
        }),
    }
}

#[derive(Default)]
pub struct English {
    pub title: Option<String>,
    pub message: Option<String>,
}

pub struct IncidentDraft {
    pub title: String,
    pub impact: Option<String>,
    pub services: Option<Vec<String>>,
    pub state: Option<String>,
    pub message: String,
    pub english: English,
}

pub struct MaintenanceDraft {
    pub title: String,
    pub starts: Option<String>,
    pub ends: String,
    pub services: Option<Vec<String>>,
    pub message: Option<String>,
    pub english: English,
}

pub struct MaintenanceWords {
    pub title: Option<String>,
    pub message: Option<String>,
    pub english: English,
}

fn put(body: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        body.insert(key.to_owned(), Value::String(value.to_owned()));
    }
}

fn put_english(body: &mut Map<String, Value>, english: &English) {
    put(body, "englishTitle", english.title.as_deref());
    put(body, "englishMessage", english.message.as_deref());
}

fn put_list(body: &mut Map<String, Value>, key: &str, value: Option<&[String]>) {
    if let Some(list) = value {
        body.insert(
            key.to_owned(),
            Value::Array(list.iter().cloned().map(Value::String).collect()),
        );
    }
}

pub fn incident_body(draft: &IncidentDraft) -> Value {
    let mut body = Map::new();
    put(&mut body, "title", Some(&draft.title));
    put(&mut body, "impact", draft.impact.as_deref());
    put_list(&mut body, "components", draft.services.as_deref());
    put(&mut body, "state", draft.state.as_deref());
    put(&mut body, "message", Some(&draft.message));
    put_english(&mut body, &draft.english);
    Value::Object(body)
}

pub fn update_body(
    state: Option<&str>,
    message: &str,
    impact: Option<&str>,
    english: &English,
) -> Value {
    let mut body = Map::new();
    put(&mut body, "state", state);
    put(&mut body, "message", Some(message));
    put(&mut body, "impact", impact);
    put_english(&mut body, english);
    Value::Object(body)
}

pub fn resolve_body(message: Option<&str>, english: &English) -> Value {
    let mut body = Map::new();
    put(&mut body, "message", message);
    put_english(&mut body, english);
    Value::Object(body)
}

pub fn maintenance_body(draft: &MaintenanceDraft) -> Value {
    let mut body = Map::new();
    put(&mut body, "title", Some(&draft.title));
    put(&mut body, "startsAt", draft.starts.as_deref());
    put(&mut body, "endsAt", Some(&draft.ends));
    put_list(&mut body, "components", draft.services.as_deref());
    put(&mut body, "message", draft.message.as_deref());
    put_english(&mut body, &draft.english);
    Value::Object(body)
}

pub fn words_body(words: &MaintenanceWords) -> Value {
    let mut body = Map::new();
    put(&mut body, "title", words.title.as_deref());
    put(&mut body, "message", words.message.as_deref());
    put_english(&mut body, &words.english);
    Value::Object(body)
}

pub fn state_word(state: &str) -> &str {
    match state {
        "investigating" => "investigando",
        "identified" => "identificado",
        "monitoring" => "vigilando",
        "resolved" => "resuelto",
        other => other,
    }
}

pub fn impact_word(impact: &str) -> &str {
    match impact {
        "none" => "informativo",
        "minor" => "leve",
        "major" => "grave",
        "critical" => "crítico",
        other => other,
    }
}

pub fn level_word(level: &str) -> &str {
    match level {
        "operational" => "todo funciona",
        "maintenance" => "en mantenimiento",
        "degraded" => "rendimiento degradado",
        "partial-outage" => "interrupción parcial",
        "major-outage" => "interrupción grave",
        "down" => "caído",
        other => other,
    }
}

pub fn phase_word(phase: &str) -> &str {
    match phase {
        "upcoming" => "programado",
        "in-progress" => "en curso",
        "completed" => "terminado",
        other => other,
    }
}

pub fn level_style(level: &str) -> owo_colors::Style {
    match level {
        "operational" => theme::success(),
        "maintenance" => theme::info(),
        "degraded" => theme::warning(),
        _ => theme::danger(),
    }
}

fn impact_style(impact: &str) -> owo_colors::Style {
    match impact {
        "none" => theme::info(),
        "minor" => theme::warning(),
        _ => theme::danger(),
    }
}

fn affected_word(affected: &[String]) -> String {
    if affected.is_empty() {
        "toda la página".to_owned()
    } else {
        sanitise::plain(&affected.join(", "))
    }
}

pub fn print_incident(incident: &StatusIncident) {
    let open = incident.state != "resolved";
    println!(
        "  {} {}  {}, {}",
        if open { "●" } else { "○" }.style(if open {
            impact_style(&incident.impact)
        } else {
            theme::success()
        }),
        sanitise::plain(&incident.title).style(theme::strong()),
        impact_word(&incident.impact).style(impact_style(&incident.impact)),
        state_word(&incident.state),
    );
    println!(
        "    {}",
        format!(
            "{}, {}, {}",
            incident.id,
            time::when(&incident.created_at),
            affected_word(&incident.affected)
        )
        .style(theme::muted())
    );
    for update in incident.updates.iter().take(3) {
        println!(
            "    {} {} {}",
            state_word(&update.state).style(theme::emphasis()),
            time::when(&update.created_at).style(theme::muted()),
            sanitise::plain(update.message.lines().next().unwrap_or_default()),
        );
    }
}

fn subscribers_sentence(subscribers: u64) -> String {
    match subscribers {
        0 => "Nadie recibe los avisos por correo todavía.".to_owned(),
        1 => "Una persona recibe los avisos por correo.".to_owned(),
        many => format!("{many} personas reciben los avisos por correo."),
    }
}

pub async fn incidents(client: &ApiClient, target: StatusTarget<'_>, format: Format) -> Result<()> {
    let resolved = resolve(client, &target).await?;
    let answer = client.status_timeline(&resolved.base).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let timeline = &answer.body.timeline;
    if let Some(subscribers) = timeline.subscribers {
        println!(
            "  {}",
            subscribers_sentence(subscribers).style(theme::muted())
        );
    }
    let incidents = &timeline.incidents;
    if incidents.is_empty() {
        println!(
            "  {}",
            format!(
                "Ningún incidente en los últimos 90 días. fundaia {} --title …",
                resolved.hint
            )
            .style(theme::muted())
        );
        return Ok(());
    }
    for incident in incidents {
        print_incident(incident);
        println!();
    }
    Ok(())
}

pub async fn open_incident(
    client: &ApiClient,
    target: StatusTarget<'_>,
    draft: IncidentDraft,
    format: Format,
) -> Result<()> {
    let resolved = resolve(client, &target).await?;
    let answer = client
        .open_status_incident(&resolved.base, &incident_body(&draft))
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} Incidente publicado",
        theme::CHECK.style(theme::success())
    );
    print_incident(&answer.body.incident);
    Ok(())
}

pub async fn update_incident(
    client: &ApiClient,
    target: StatusTarget<'_>,
    incident: &str,
    body: Value,
    format: Format,
) -> Result<()> {
    let resolved = resolve(client, &target).await?;
    let answer = client
        .post_status_update(&resolved.base, incident, &body)
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} Novedad publicada",
        theme::CHECK.style(theme::success())
    );
    print_incident(&answer.body.incident);
    Ok(())
}

pub async fn resolve_incident(
    client: &ApiClient,
    target: StatusTarget<'_>,
    incident: &str,
    body: Value,
    format: Format,
) -> Result<()> {
    let resolved = resolve(client, &target).await?;
    let answer = client
        .resolve_status_incident(&resolved.base, incident, &body)
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} Incidente resuelto",
        theme::CHECK.style(theme::success())
    );
    print_incident(&answer.body.incident);
    Ok(())
}

pub async fn remove_incident(
    client: &ApiClient,
    target: StatusTarget<'_>,
    incident: &str,
    format: Format,
) -> Result<()> {
    let resolved = resolve(client, &target).await?;
    let answer = client
        .remove_status_incident(&resolved.base, incident)
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} Borrado \"{}\" con toda su historia",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&answer.body.removed.title)
    );
    Ok(())
}

fn maintenance_row(maintenance: &StatusMaintenance) -> Vec<Cell> {
    vec![
        Cell::styled(sanitise::plain(&maintenance.title), theme::strong()),
        Cell::styled(
            phase_word(&maintenance.phase).to_owned(),
            if maintenance.phase == "in-progress" {
                theme::info()
            } else {
                theme::muted()
            },
        ),
        Cell::plain(time::when(&maintenance.starts_at)),
        Cell::plain(time::when(&maintenance.ends_at)),
        Cell::styled(affected_word(&maintenance.affected), theme::muted()),
        Cell::styled(maintenance.id.clone(), theme::muted()),
    ]
}

pub async fn maintenance(
    client: &ApiClient,
    target: StatusTarget<'_>,
    format: Format,
) -> Result<()> {
    let resolved = resolve(client, &target).await?;
    let answer = client.status_timeline(&resolved.base).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let mut table = Table::new(&[
        "mantenimiento",
        "fase",
        "empieza",
        "termina",
        "afecta a",
        "id",
    ]);
    for one in &answer.body.timeline.maintenance {
        table.push(maintenance_row(one));
    }
    table.print_or("Ningún mantenimiento programado.".style(theme::muted()));
    Ok(())
}

pub async fn schedule_maintenance(
    client: &ApiClient,
    target: StatusTarget<'_>,
    draft: MaintenanceDraft,
    format: Format,
) -> Result<()> {
    let resolved = resolve(client, &target).await?;
    let answer = client
        .schedule_status_maintenance(&resolved.base, &maintenance_body(&draft))
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let maintenance = &answer.body.maintenance;
    println!(
        "  {} Mantenimiento \"{}\" {}, {} → {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&maintenance.title).style(theme::strong()),
        phase_word(&maintenance.phase),
        time::when(&maintenance.starts_at),
        time::when(&maintenance.ends_at),
    );
    Ok(())
}

pub async fn correct_maintenance(
    client: &ApiClient,
    maintenance: &str,
    words: MaintenanceWords,
    format: Format,
) -> Result<()> {
    let answer = client
        .correct_platform_maintenance(maintenance, &words_body(&words))
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} Mantenimiento \"{}\" corregido, con las mismas fechas",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&answer.body.maintenance.title)
    );
    Ok(())
}

pub async fn cancel_maintenance(
    client: &ApiClient,
    target: StatusTarget<'_>,
    maintenance: &str,
    format: Format,
) -> Result<()> {
    let resolved = resolve(client, &target).await?;
    let answer = client
        .cancel_status_maintenance(&resolved.base, maintenance)
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let what = if answer.body.outcome.as_deref() == Some("ended") {
        "terminado ahora"
    } else {
        "cancelado"
    };
    println!(
        "  {} Mantenimiento \"{}\" {what}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&answer.body.maintenance.title)
    );
    Ok(())
}

pub async fn platform(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.platform_status().await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let view = &answer.body;
    let level = view.level.as_deref().unwrap_or(&view.status);
    println!(
        "  {} ({} en {} días)",
        level_word(level).style(level_style(level)),
        uptime_word(view.uptime_percent),
        view.window_days.unwrap_or(90)
    );
    println!();

    let mut table = Table::new(&["componente", "estado", "disponibilidad", "ahora"]);
    for component in &view.components {
        let level = component.level.as_deref().unwrap_or(&component.status);
        table.push(vec![
            Cell::styled(sanitise::plain(&component.name), theme::strong()),
            Cell::styled(level_word(level).to_owned(), level_style(level)),
            Cell::plain(uptime_word(component.uptime_percent)),
            Cell::styled(sanitise::plain(&component.detail), theme::muted()),
        ]);
    }
    table.print_or("");

    for incident in &view.incidents {
        println!();
        print_incident(incident);
    }
    let coming: Vec<&StatusMaintenance> = view
        .maintenance
        .iter()
        .filter(|one| one.phase != "completed")
        .collect();
    if !coming.is_empty() {
        println!();
        let mut table = Table::new(&[
            "mantenimiento",
            "fase",
            "empieza",
            "termina",
            "afecta a",
            "id",
        ]);
        for one in coming {
            table.push(maintenance_row(one));
        }
        table.print_or("");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> IncidentDraft {
        IncidentDraft {
            title: "API lenta".to_owned(),
            impact: Some("major".to_owned()),
            services: Some(vec!["api".to_owned()]),
            state: None,
            message: "Mirando.".to_owned(),
            english: English::default(),
        }
    }

    #[test]
    fn it_should_say_how_many_people_get_the_notices() {
        assert_eq!(
            [0, 1, 12].map(subscribers_sentence),
            [
                "Nadie recibe los avisos por correo todavía.",
                "Una persona recibe los avisos por correo.",
                "12 personas reciben los avisos por correo."
            ]
        );
    }

    #[test]
    fn it_should_send_the_services_as_components() {
        assert_eq!(incident_body(&draft())["components"][0], "api");
    }

    #[test]
    fn it_should_leave_out_a_state_nobody_chose() {
        assert!(incident_body(&draft()).get("state").is_none());
    }

    #[test]
    fn it_should_resolve_with_an_empty_body_without_a_message() {
        assert_eq!(
            resolve_body(None, &English::default()),
            serde_json::json!({})
        );
    }

    #[test]
    fn it_should_send_the_end_of_a_maintenance_as_written() {
        let body = maintenance_body(&MaintenanceDraft {
            title: "Base de datos".to_owned(),
            starts: None,
            ends: "2h".to_owned(),
            services: None,
            message: None,
            english: English::default(),
        });
        assert_eq!(body["endsAt"], "2h");
    }

    #[test]
    fn it_should_send_an_update_with_its_english() {
        let english = English {
            title: None,
            message: Some("Still on it.".to_owned()),
        };
        assert_eq!(
            update_body(None, "Seguimos.", None, &english),
            serde_json::json!({ "message": "Seguimos.", "englishMessage": "Still on it." })
        );
    }

    #[test]
    fn it_should_correct_only_the_words_somebody_wrote() {
        let words = MaintenanceWords {
            title: None,
            message: None,
            english: English {
                title: Some("Restart".to_owned()),
                message: Some(String::new()),
            },
        };
        assert_eq!(
            words_body(&words),
            serde_json::json!({ "englishTitle": "Restart", "englishMessage": "" })
        );
    }

    #[test]
    fn it_should_say_a_major_incident_is_grave() {
        assert_eq!(impact_word("major"), "grave");
    }

    #[test]
    fn it_should_say_a_partial_outage_in_spanish() {
        assert_eq!(level_word("partial-outage"), "interrupción parcial");
    }

    #[test]
    fn it_should_say_a_maintenance_in_progress_is_running() {
        assert_eq!(phase_word("in-progress"), "en curso");
    }

    #[test]
    fn it_should_say_an_identified_incident_in_spanish() {
        assert_eq!(state_word("identified"), "identificado");
    }

    #[test]
    fn it_should_say_an_incident_without_services_covers_the_page() {
        assert_eq!(affected_word(&[]), "toda la página");
    }
}
