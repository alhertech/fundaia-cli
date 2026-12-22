use anyhow::Result;
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use crate::api::client::ApiClient;
use crate::api::models::{Monitor, MonitorPing, PingAddress};
use crate::commands::read::sparkline;
use crate::exit;
use crate::output::{self, Format};
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;
use crate::render::time;

pub struct MonitorDraft<'a> {
    pub project: &'a str,
    pub service: Option<&'a str>,
    pub url: Option<&'a str>,
    pub path: Option<&'a str>,
    pub internal: bool,
    pub every: Option<u32>,
    pub timeout: Option<u32>,
    pub expect: Option<&'a str>,
    pub keyword: Option<&'a str>,
    pub failures: Option<u32>,
    pub wake: bool,
    pub name: Option<&'a str>,
    pub heartbeat: bool,
    pub cron: Option<&'a str>,
    pub zone: Option<&'a str>,
    pub grace: Option<u32>,
    pub task: Option<&'a str>,
}

#[derive(Default)]
pub struct MonitorChange<'a> {
    pub name: Option<&'a str>,
    pub path: Option<&'a str>,
    pub url: Option<&'a str>,
    pub via: Option<&'a str>,
    pub every: Option<u32>,
    pub timeout: Option<u32>,
    pub expect: Option<&'a str>,
    pub keyword: Option<Option<&'a str>>,
    pub failures: Option<u32>,
    pub wake: Option<bool>,
    pub cron: Option<&'a str>,
    pub zone: Option<&'a str>,
    pub grace: Option<u32>,
}

pub async fn list(client: &ApiClient, project_reference: &str, format: Format) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.monitors(&project.id).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let mut table = Table::new(&[
        "monitor",
        "estado",
        "comprueba",
        "cada",
        "24 h",
        "30 días",
        "última",
    ]);
    for monitor in &answer.body.monitors {
        table.push(vec![
            Cell::styled(sanitise::plain(&monitor.name), theme::strong()),
            state_cell(&monitor.state),
            Cell::styled(sanitise::plain(&monitor.target), theme::muted()),
            Cell::plain(every_word(monitor)),
            Cell::plain(percent_word(monitor.uptime.day)),
            Cell::plain(percent_word(monitor.uptime.month)),
            Cell::styled(last_check(monitor), theme::muted()),
        ]);
    }

    table.print_or(format_args!(
        "`{}` no tiene monitores. fundaia monitors add {} <servicio> --path /health, o --heartbeat --every 1h para un cron",
        project.name, project.slug
    ));
    Ok(())
}

pub async fn show(
    client: &ApiClient,
    project_reference: &str,
    monitor: &str,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.monitor(&project.id, monitor).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let monitor = &answer.body.monitor;
    println!();
    println!(
        "  {} {}",
        sanitise::plain(&monitor.name).style(theme::strong()),
        state_word(&monitor.state).style(theme::state_style(state_tone(&monitor.state))),
    );
    println!(
        "  {} {}",
        if monitor.heartbeat.is_some() {
            "espera"
        } else {
            "comprueba"
        }
        .style(theme::muted()),
        sanitise::plain(&monitor.target)
    );
    match &monitor.heartbeat {
        Some(heartbeat) => {
            if let Some(hint) = &heartbeat.token_hint {
                println!(
                    "  {} …/api/infra/ping/{} (solo se ve al crearla, y fundaia monitors rotate da otra)",
                    "dirección".style(theme::muted()),
                    sanitise::plain(hint)
                );
            }
            if let Some(task) = &heartbeat.scheduled_task {
                println!(
                    "  {} {}",
                    "lo avisa la tarea".style(theme::muted()),
                    sanitise::plain(task.name.as_deref().unwrap_or(&task.id))
                );
            }
            println!(
                "  {} {}",
                "último aviso".style(theme::muted()),
                last_ping(monitor)
            );
            if let Some(due) = heartbeat.due_at.as_deref().and_then(time::relative_time) {
                if monitor.state != "down" && monitor.enabled {
                    println!("  {} {due}", "el próximo, antes de".style(theme::muted()));
                }
            }
            if let Some(message) = &heartbeat.last_message {
                println!(
                    "  {} {}",
                    "mensaje".style(theme::muted()),
                    sanitise::plain(message.lines().next().unwrap_or_default())
                );
            }
        }
        None => {
            println!(
                "  {} {}, espera {}, {} fallos seguidos para darlo por caído",
                "cada".style(theme::muted()),
                seconds_word(monitor.interval_seconds),
                sanitise::plain(&monitor.expected_status),
                monitor.failures_to_alert,
            );
            if let Some(keyword) = &monitor.keyword {
                println!(
                    "  {} \"{}\"",
                    "debe contener".style(theme::muted()),
                    sanitise::plain(keyword)
                );
            }
        }
    }
    println!(
        "  {} 24 h {}, 7 días {}, 30 días {}",
        "disponible".style(theme::muted()),
        percent_word(monitor.uptime.day),
        percent_word(monitor.uptime.week),
        percent_word(monitor.uptime.month),
    );
    let times: Vec<u64> = monitor
        .sparkline
        .iter()
        .map(|point| point.average_millis.unwrap_or(0))
        .collect();
    if times.iter().any(|value| *value > 0) {
        println!(
            "  {} {}",
            if monitor.heartbeat.is_some() {
                "duración, últimas 24 h"
            } else {
                "respuesta, últimas 24 h"
            }
            .style(theme::muted()),
            sparkline(&times).style(theme::accent())
        );
    }
    if monitor.heartbeat.is_none() {
        println!(
            "  {} {}",
            "última".style(theme::muted()),
            last_check(monitor)
        );
    }
    if let Some(error) = &monitor.last_error {
        println!("  {}", sanitise::plain(error).style(theme::danger()));
    }
    if !monitor.pings.is_empty() {
        println!();
        let mut table = Table::new(&["aviso", "cuándo", "duró", "mensaje"]);
        for ping in monitor.pings.iter().take(10) {
            table.push(ping_row(ping));
        }
        table.print_or(format_args!(""));
    }
    println!();
    Ok(())
}

pub async fn add(client: &ApiClient, draft: MonitorDraft<'_>, format: Format) -> Result<()> {
    if let Some(refusal) = heartbeat_only_refusal(&draft) {
        return Err(exit::Refused::invalid(refusal).into());
    }
    if draft.heartbeat {
        return add_heartbeat(client, draft, format).await;
    }
    if draft.service.is_none() == draft.url.is_none() {
        return Err(exit::Refused::invalid(
            "di qué comprobar, que puede ser un servicio, una dirección con --url o un cron con --heartbeat",
        )
        .into());
    }

    let project = client.find_project(draft.project).await?;
    let service_environment_id = match draft.service {
        Some(reference) => Some(client.find_service(&project.id, reference).await?.id),
        None => None,
    };
    let answer = client
        .create_monitor(
            &project.id,
            &add_body(&draft, service_environment_id.as_deref()),
        )
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let monitor = &answer.body.monitor;
    println!(
        "  {} {} comprueba {} cada {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&monitor.name).style(theme::strong()),
        sanitise::plain(&monitor.target),
        seconds_word(monitor.interval_seconds),
    );
    Ok(())
}

async fn add_heartbeat(client: &ApiClient, draft: MonitorDraft<'_>, format: Format) -> Result<()> {
    if let Some(problem) = heartbeat_refusal(&draft) {
        return Err(exit::Refused::invalid(problem).into());
    }

    let project = client.find_project(draft.project).await?;
    let answer = client
        .create_monitor(&project.id, &heartbeat_body(&draft))
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let monitor = &answer.body.monitor;
    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&monitor.name).style(theme::strong()),
        sanitise::plain(&monitor.target).to_lowercase(),
    );
    if let Some(ping) = &answer.body.ping {
        print_address(ping);
    }
    Ok(())
}

pub async fn rotate(
    client: &ApiClient,
    project_reference: &str,
    monitor: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let found = client.monitor(&project.id, monitor).await?.body.monitor;
    if let Some(problem) = rotation_refusal(&found, confirmation) {
        return Err(exit::Refused::invalid(problem).into());
    }
    let answer = client.rotate_monitor_ping(&project.id, &found.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!(
        "  {} {} tiene una dirección nueva y la anterior ya no responde",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&answer.body.monitor.name).style(theme::strong()),
    );
    if let Some(ping) = &answer.body.ping {
        print_address(ping);
    }
    Ok(())
}

fn rotation_refusal(monitor: &Monitor, confirmation: Option<&str>) -> Option<String> {
    let heartbeat = monitor.heartbeat.as_ref()?;
    if heartbeat.last_ping_at.is_none() || confirmation == Some(monitor.name.as_str()) {
        return None;
    }
    Some(format!(
        "la dirección de `{}` ya recibe avisos y dejará de funcionar. Repite su nombre con --confirm {}",
        sanitise::plain(&monitor.name),
        shell_word(&monitor.name)
    ))
}

fn print_address(ping: &PingAddress) {
    println!();
    println!(
        "  {}",
        "Guárdala ahora, porque no se vuelve a mostrar.".style(theme::warning())
    );
    println!("  {}", sanitise::plain(&ping.url).style(theme::accent()));
    println!();
    for (title, snippet) in snippets_of(ping) {
        if snippet.is_empty() {
            continue;
        }
        println!("  {}", title.style(theme::muted()));
        for line in snippet.lines() {
            println!("    {}", sanitise::plain(line));
        }
        println!();
    }
}

fn snippets_of(ping: &PingAddress) -> [(&'static str, &str); 4] {
    [
        (
            "En crontab, avisa si la tarea termina bien.",
            ping.snippets.crontab.as_str(),
        ),
        (
            "Con el código de salida, donde 0 va bien y otro cae al momento.",
            ping.snippets.outcome.as_str(),
        ),
        (
            "Con duración y las últimas líneas de la salida (bash).",
            ping.snippets.measured.as_str(),
        ),
        (
            "Al final de un job de GitHub Actions.",
            ping.snippets.github_actions.as_str(),
        ),
    ]
}

pub async fn edit(
    client: &ApiClient,
    project_reference: &str,
    monitor: &str,
    change: MonitorChange<'_>,
    format: Format,
) -> Result<()> {
    if change_body(&change, false)
        .as_object()
        .is_none_or(Map::is_empty)
    {
        return Err(exit::Refused::invalid(
            "nada que cambiar. Usa --name, --path, --url, --every, --timeout, --expect, --keyword, --failures, --wake, --cron, --zone o --grace",
        )
        .into());
    }

    let project = client.find_project(project_reference).await?;
    let heartbeat = if change.every.is_some() {
        client
            .monitor(&project.id, monitor)
            .await?
            .body
            .monitor
            .heartbeat
            .is_some()
    } else {
        false
    };
    let answer = client
        .update_monitor(&project.id, monitor, &change_body(&change, heartbeat))
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let monitor = &answer.body.monitor;
    if monitor.heartbeat.is_some() {
        println!(
            "  {} {} {}",
            theme::CHECK.style(theme::success()),
            sanitise::plain(&monitor.name).style(theme::strong()),
            sanitise::plain(&monitor.target).to_lowercase(),
        );
        return Ok(());
    }
    println!(
        "  {} {} comprueba {} cada {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&monitor.name).style(theme::strong()),
        sanitise::plain(&monitor.target),
        seconds_word(monitor.interval_seconds),
    );
    Ok(())
}

pub async fn switch(
    client: &ApiClient,
    project_reference: &str,
    monitor: &str,
    enabled: bool,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client
        .update_monitor(
            &project.id,
            monitor,
            &serde_json::json!({ "enabled": enabled }),
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&answer.body.monitor.name).style(theme::strong()),
        if enabled {
            "vuelve a comprobarse"
        } else {
            "en pausa, con su historia"
        }
        .style(theme::muted()),
    );
    Ok(())
}

pub async fn remove(
    client: &ApiClient,
    project_reference: &str,
    monitor: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let found = client.monitor(&project.id, monitor).await?.body.monitor;

    if confirmation != Some(found.name.as_str()) {
        return Err(exit::Refused::invalid(format!(
            "borrar el monitor `{}` se lleva su historia. Repite su nombre con --confirm {}",
            sanitise::plain(&found.name),
            shell_word(&found.name)
        ))
        .into());
    }

    let removal = client.delete_monitor(&project.id, &found.id).await?;
    if format.is_json() {
        output::emit(&removal);
        return Ok(());
    }

    println!(
        "  {} {} borrado",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&found.name).style(theme::strong()),
    );
    Ok(())
}

pub fn parse_seconds(text: &str) -> Result<u32, String> {
    let trimmed = text.trim().to_lowercase();
    let (digits, factor) = if let Some(minutes) = trimmed.strip_suffix("min") {
        (minutes, 60)
    } else if let Some(minutes) = trimmed.strip_suffix('m') {
        (minutes, 60)
    } else if let Some(hours) = trimmed.strip_suffix('h') {
        (hours, 3_600)
    } else if let Some(days) = trimmed.strip_suffix('d') {
        (days, 86_400)
    } else if let Some(seconds) = trimmed.strip_suffix('s') {
        (seconds, 1)
    } else {
        (trimmed.as_str(), 1)
    };

    digits
        .trim()
        .parse::<u32>()
        .ok()
        .and_then(|value| value.checked_mul(factor))
        .filter(|value| *value > 0)
        .ok_or_else(|| {
            format!("`{text}` no es una duración. Escribe, por ejemplo, 30s, 90, 5m, 2h o 1d")
        })
}

fn heartbeat_only_refusal(draft: &MonitorDraft<'_>) -> Option<&'static str> {
    let heartbeat_only = draft.cron.is_some()
        || draft.zone.is_some()
        || draft.grace.is_some()
        || draft.task.is_some();
    if heartbeat_only && !draft.heartbeat {
        return Some(
            "--cron, --zone, --grace y --task son de un monitor de cron, así que añade --heartbeat",
        );
    }
    None
}

fn heartbeat_refusal(draft: &MonitorDraft<'_>) -> Option<&'static str> {
    if draft.service.is_some() || draft.url.is_some() || draft.path.is_some() || draft.internal {
        return Some("un monitor de cron no comprueba nada, sino que espera el aviso de tu trabajo, sin servicio, --url ni --path");
    }
    if draft.timeout.is_some()
        || draft.expect.is_some()
        || draft.keyword.is_some()
        || draft.failures.is_some()
        || draft.wake
    {
        return Some("--timeout, --expect, --keyword, --failures y --wake son de los monitores que comprueban. Un cron tiene --every o --cron y --grace");
    }
    if draft.every.is_some() && draft.cron.is_some() {
        return Some("un monitor de cron espera cada cierto tiempo (--every) o según un cron (--cron), no las dos cosas");
    }
    if draft.zone.is_some() && draft.cron.is_none() {
        return Some("--zone dice en qué zona se lee --cron, así que pásalos juntos");
    }
    if draft.every.is_none() && draft.cron.is_none() && draft.task.is_none() {
        return Some(
            "di cuándo debería avisar, con --every 1h, --cron \"0 3 * * *\" o --task <tarea>",
        );
    }
    None
}

fn heartbeat_body(draft: &MonitorDraft<'_>) -> Value {
    let mut body = Map::new();
    body.insert("kind".into(), "heartbeat".into());
    if let Some(every) = draft.every {
        body.insert("periodSeconds".into(), every.into());
    }
    if let Some(cron) = draft.cron {
        body.insert("cronExpression".into(), cron.into());
    }
    if let Some(zone) = draft.zone {
        body.insert("cronTimezone".into(), zone.into());
    }
    if let Some(grace) = draft.grace {
        body.insert("graceSeconds".into(), grace.into());
    }
    if let Some(task) = draft.task {
        body.insert("scheduledTaskId".into(), task.into());
    }
    if let Some(name) = draft.name {
        body.insert("name".into(), name.into());
    }
    Value::Object(body)
}

fn add_body(draft: &MonitorDraft<'_>, service_environment_id: Option<&str>) -> Value {
    let mut body = Map::new();
    if let Some(id) = service_environment_id {
        body.insert("serviceEnvironmentId".into(), id.into());
        body.insert(
            "via".into(),
            if draft.internal { "internal" } else { "public" }.into(),
        );
        if draft.wake {
            body.insert("wake".into(), true.into());
        }
    }
    if let Some(url) = draft.url {
        body.insert("url".into(), url.into());
    }
    if let Some(path) = draft.path {
        body.insert("path".into(), path.into());
    }
    if let Some(every) = draft.every {
        body.insert("intervalSeconds".into(), every.into());
    }
    if let Some(timeout) = draft.timeout {
        body.insert("timeoutSeconds".into(), timeout.into());
    }
    if let Some(expect) = draft.expect {
        body.insert("expectedStatus".into(), expect.into());
    }
    if let Some(keyword) = draft.keyword {
        body.insert("keyword".into(), keyword.into());
    }
    if let Some(failures) = draft.failures {
        body.insert("failuresToAlert".into(), failures.into());
    }
    if let Some(name) = draft.name {
        body.insert("name".into(), name.into());
    }
    Value::Object(body)
}

fn change_body(change: &MonitorChange<'_>, heartbeat: bool) -> Value {
    let mut body = Map::new();
    if let Some(cron) = change.cron {
        body.insert("cronExpression".into(), cron.into());
    }
    if let Some(zone) = change.zone {
        body.insert("cronTimezone".into(), zone.into());
    }
    if let Some(grace) = change.grace {
        body.insert("graceSeconds".into(), grace.into());
    }
    if let Some(name) = change.name {
        body.insert("name".into(), name.into());
    }
    if let Some(path) = change.path {
        body.insert("path".into(), path.into());
    }
    if let Some(url) = change.url {
        body.insert("url".into(), url.into());
    }
    if let Some(via) = change.via {
        body.insert("via".into(), via.into());
    }
    if let Some(every) = change.every {
        body.insert(
            if heartbeat {
                "periodSeconds"
            } else {
                "intervalSeconds"
            }
            .into(),
            every.into(),
        );
    }
    if let Some(timeout) = change.timeout {
        body.insert("timeoutSeconds".into(), timeout.into());
    }
    if let Some(expect) = change.expect {
        body.insert("expectedStatus".into(), expect.into());
    }
    match change.keyword {
        Some(Some(keyword)) => {
            body.insert("keyword".into(), keyword.into());
        }
        Some(None) => {
            body.insert("keyword".into(), Value::Null);
        }
        None => {}
    }
    if let Some(failures) = change.failures {
        body.insert("failuresToAlert".into(), failures.into());
    }
    if let Some(wake) = change.wake {
        body.insert("wake".into(), wake.into());
    }
    Value::Object(body)
}

fn state_word(state: &str) -> &str {
    match state {
        "up" => "en marcha",
        "down" => "caído",
        "sleeping" => "durmiendo",
        "paused" => "en pausa",
        _ => "comprobando",
    }
}

fn state_tone(state: &str) -> &'static str {
    match state {
        "up" => "active",
        "down" => "failed",
        "sleeping" => "sleeping",
        _ => "queued",
    }
}

fn state_cell(state: &str) -> Cell {
    Cell::styled(state_word(state), theme::state_style(state_tone(state)))
}

fn every_word(monitor: &Monitor) -> String {
    match &monitor.heartbeat {
        Some(heartbeat) => heartbeat
            .schedule
            .as_deref()
            .map(sanitise::plain)
            .unwrap_or_else(|| "sin horario".to_owned()),
        None => seconds_word(monitor.interval_seconds),
    }
}

pub fn ping_word(kind: &str) -> &'static str {
    match kind {
        "ok" => "correcto",
        "start" => "empezó",
        "fail" => "falló",
        "late" => "no llegó",
        _ => "aviso",
    }
}

fn ping_tone(kind: &str) -> &'static str {
    match kind {
        "ok" => "active",
        "fail" => "failed",
        "late" => "crashed",
        _ => "queued",
    }
}

fn ping_row(ping: &MonitorPing) -> Vec<Cell> {
    let when = time::relative_time(&ping.at).unwrap_or_else(|| ping.at.clone());
    let source = if ping.source == "task" {
        " (tarea)"
    } else {
        ""
    };
    vec![
        Cell::styled(
            format!("{}{source}", ping_word(&ping.kind)),
            theme::state_style(ping_tone(&ping.kind)),
        ),
        Cell::styled(when, theme::muted()),
        Cell::plain(ping.duration_millis.map(duration_word).unwrap_or_default()),
        Cell::styled(
            sanitise::plain(
                ping.message
                    .as_deref()
                    .and_then(|message| message.lines().next())
                    .unwrap_or_default(),
            ),
            theme::muted(),
        ),
    ]
}

pub fn duration_word(millis: u64) -> String {
    if millis < 1_000 {
        return format!("{millis} ms");
    }
    let seconds = (millis + 500) / 1_000;
    if seconds < 60 {
        return format!("{seconds} s");
    }
    let minutes = seconds / 60;
    if minutes < 60 {
        return if seconds.is_multiple_of(60) {
            format!("{minutes} min")
        } else {
            format!("{minutes} min {} s", seconds % 60)
        };
    }
    if minutes.is_multiple_of(60) {
        format!("{} h", minutes / 60)
    } else {
        format!("{} h {} min", minutes / 60, minutes % 60)
    }
}

fn last_ping(monitor: &Monitor) -> String {
    let Some(heartbeat) = &monitor.heartbeat else {
        return "nunca".to_owned();
    };
    let when = heartbeat
        .last_ping_at
        .as_deref()
        .and_then(time::relative_time)
        .unwrap_or_else(|| "nunca".to_owned());
    let kind = heartbeat
        .last_ping_kind
        .as_deref()
        .map(|kind| format!(", {}", ping_word(kind)))
        .unwrap_or_default();
    let took = heartbeat
        .last_duration_millis
        .map(|millis| format!(", tardó {}", duration_word(millis)))
        .unwrap_or_default();
    let running = if heartbeat.running { ", en marcha" } else { "" };
    format!("{when}{kind}{took}{running}")
}

pub fn seconds_word(seconds: u32) -> String {
    if seconds >= 60 && seconds.is_multiple_of(60) {
        format!("{} min", seconds / 60)
    } else {
        format!("{seconds} s")
    }
}

pub fn percent_word(value: Option<f64>) -> String {
    match value {
        None => "sin datos".to_owned(),
        Some(percent) => format!(
            "{} %",
            format!("{percent:.2}")
                .trim_end_matches('0')
                .trim_end_matches('.')
        )
        .replace('.', ","),
    }
}

fn last_check(monitor: &Monitor) -> String {
    let when = monitor
        .last_checked_at
        .as_deref()
        .and_then(time::relative_time)
        .unwrap_or_else(|| "nunca".to_owned());
    match (monitor.last_status_code, monitor.last_response_millis) {
        (Some(status), Some(millis)) => format!("{when}, {status} en {millis} ms"),
        _ => when,
    }
}

pub fn shell_word(name: &str) -> String {
    if name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' || c == '/')
    {
        name.to_owned()
    } else {
        format!("'{}'", name.replace('\'', "'\\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draft() -> MonitorDraft<'static> {
        MonitorDraft {
            project: "tienda",
            service: Some("api"),
            url: None,
            path: Some("/health"),
            internal: true,
            every: Some(30),
            timeout: None,
            expect: None,
            keyword: None,
            failures: None,
            wake: false,
            name: None,
            heartbeat: false,
            cron: None,
            zone: None,
            grace: None,
            task: None,
        }
    }

    fn heartbeat_draft() -> MonitorDraft<'static> {
        MonitorDraft {
            service: None,
            path: None,
            internal: false,
            every: Some(300),
            heartbeat: true,
            grace: Some(120),
            name: Some("Copia"),
            ..draft()
        }
    }

    #[test]
    fn it_should_read_minutes() {
        assert_eq!(parse_seconds("5m"), Ok(300));
    }

    #[test]
    fn it_should_read_bare_seconds() {
        assert_eq!(parse_seconds("90"), Ok(90));
    }

    #[test]
    fn it_should_refuse_a_duration_it_cannot_read() {
        assert!(parse_seconds("soon").is_err());
    }

    #[test]
    fn it_should_send_the_internal_way_in_for_a_service() {
        assert_eq!(add_body(&draft(), Some("sve_1"))["via"], "internal");
    }

    #[test]
    fn it_should_send_no_way_in_for_a_url() {
        let url = MonitorDraft {
            service: None,
            url: Some("https://example.com"),
            ..draft()
        };
        assert!(add_body(&url, None).get("via").is_none());
    }

    #[test]
    fn it_should_send_a_null_keyword_to_remove_it() {
        let change = MonitorChange {
            keyword: Some(None),
            ..MonitorChange::default()
        };
        assert_eq!(
            change_body(&change, false),
            serde_json::json!({ "keyword": null })
        );
    }

    #[test]
    fn it_should_read_hours() {
        assert_eq!(parse_seconds("6h"), Ok(21_600));
    }

    #[test]
    fn it_should_read_days() {
        assert_eq!(parse_seconds("1d"), Ok(86_400));
    }

    #[test]
    fn it_should_send_a_heartbeat_with_its_period_and_grace() {
        assert_eq!(
            heartbeat_body(&heartbeat_draft()),
            serde_json::json!({
                "kind": "heartbeat",
                "periodSeconds": 300,
                "graceSeconds": 120,
                "name": "Copia",
            })
        );
    }

    #[test]
    fn it_should_send_a_heartbeat_cron_with_its_zone() {
        let cron = MonitorDraft {
            every: None,
            cron: Some("0 3 * * *"),
            zone: Some("Europe/Madrid"),
            ..heartbeat_draft()
        };
        assert_eq!(heartbeat_body(&cron)["cronTimezone"], "Europe/Madrid");
    }

    #[test]
    fn it_should_refuse_a_heartbeat_with_a_path() {
        let wrong = MonitorDraft {
            path: Some("/health"),
            ..heartbeat_draft()
        };
        assert!(heartbeat_refusal(&wrong).is_some());
    }

    #[test]
    fn it_should_refuse_a_heartbeat_with_a_period_and_a_cron() {
        let wrong = MonitorDraft {
            cron: Some("0 3 * * *"),
            ..heartbeat_draft()
        };
        assert!(heartbeat_refusal(&wrong).is_some());
    }

    #[test]
    fn it_should_refuse_a_heartbeat_that_does_not_say_when() {
        let wrong = MonitorDraft {
            every: None,
            ..heartbeat_draft()
        };
        assert!(heartbeat_refusal(&wrong).is_some());
    }

    #[test]
    fn it_should_refuse_a_cron_without_heartbeat() {
        let wrong = MonitorDraft {
            cron: Some("0 3 * * *"),
            ..draft()
        };
        assert!(heartbeat_only_refusal(&wrong).is_some());
    }

    #[test]
    fn it_should_let_a_heartbeat_have_a_cron() {
        let cron = MonitorDraft {
            every: None,
            cron: Some("0 3 * * *"),
            ..heartbeat_draft()
        };
        assert!(heartbeat_only_refusal(&cron).is_none());
    }

    #[test]
    fn it_should_accept_a_heartbeat_that_listens_to_a_task() {
        let task = MonitorDraft {
            every: None,
            task: Some("tsk_1"),
            ..heartbeat_draft()
        };
        assert!(heartbeat_refusal(&task).is_none());
    }

    #[test]
    fn it_should_change_the_period_of_a_heartbeat_with_every() {
        let change = MonitorChange {
            every: Some(600),
            ..MonitorChange::default()
        };
        assert_eq!(
            change_body(&change, true),
            serde_json::json!({ "periodSeconds": 600 })
        );
    }

    fn heartbeat_monitor(last_ping_at: Option<&str>) -> Monitor {
        serde_json::from_value(serde_json::json!({
            "id": "mon_1",
            "name": "Copia",
            "kind": "heartbeat",
            "state": "up",
            "heartbeat": { "lastPingAt": last_ping_at },
        }))
        .expect("a heartbeat decodes")
    }

    #[test]
    fn it_should_rotate_an_address_nobody_uses_without_asking() {
        assert!(rotation_refusal(&heartbeat_monitor(None), None).is_none());
    }

    #[test]
    fn it_should_ask_before_rotating_an_address_in_use() {
        assert!(rotation_refusal(&heartbeat_monitor(Some("2026-10-20T03:00:00Z")), None).is_some());
    }

    #[test]
    fn it_should_rotate_an_address_in_use_once_its_name_is_typed_back() {
        assert!(rotation_refusal(
            &heartbeat_monitor(Some("2026-10-20T03:00:00Z")),
            Some("Copia")
        )
        .is_none());
    }

    #[test]
    fn it_should_write_a_run_time_in_minutes_and_seconds() {
        assert_eq!(duration_word(125_000), "2 min 5 s");
    }

    #[test]
    fn it_should_call_a_late_ping_by_its_name() {
        assert_eq!(ping_word("late"), "no llegó");
    }

    #[test]
    fn it_should_write_a_percentage_the_spanish_way() {
        assert_eq!(percent_word(Some(99.95)), "99,95 %");
    }

    #[test]
    fn it_should_drop_the_decimals_of_a_whole_percentage() {
        assert_eq!(percent_word(Some(100.0)), "100 %");
    }

    #[test]
    fn it_should_say_a_minute_in_minutes() {
        assert_eq!(seconds_word(120), "2 min");
    }

    #[test]
    fn it_should_quote_a_name_with_a_space() {
        assert_eq!(shell_word("api /health"), "'api /health'");
    }
}
