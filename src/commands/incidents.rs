use anyhow::Result;
use clap::Args;
use futures_util::stream;
use futures_util::stream::{StreamExt, TryStreamExt};
use owo_colors::OwoColorize;
use serde::Serialize;

use crate::api::client::ApiClient;
use crate::api::models::{AutofixPatch, Incident};
use crate::commands::history;
use crate::output::Format;
use crate::render::table::{truncate, Cell, Table};
use crate::render::{number, theme, time};

#[derive(Args)]
pub struct AutofixArgs {
    pub project: String,
    pub service: String,

    /// `off`, `diagnose` or `pullRequest`.
    #[arg(long, value_parser = ["off", "diagnose", "pullRequest"])]
    pub mode: Option<String>,

    /// The Claude Code component that does the work, by id.
    #[arg(long)]
    pub agent: Option<String>,

    /// Which model it runs on.
    #[arg(long)]
    pub model: Option<String>,

    /// How many times a failure has to happen before it is worth an agent.
    #[arg(long)]
    pub min_occurrences: Option<u32>,

    /// Runs per day, per service.
    #[arg(long)]
    pub daily_limit: Option<u32>,
}

#[derive(Serialize)]
struct IncidentOfAService {
    #[serde(skip_serializing_if = "Option::is_none")]
    service: Option<String>,
    #[serde(flatten)]
    incident: Incident,
}

async fn incidents_of_every_service(
    client: &ApiClient,
    project_reference: &str,
    decided: bool,
) -> Result<Vec<IncidentOfAService>> {
    let project = client.find_project(project_reference).await?;
    let services = client.services(&project.id).await?.services;
    let found: Vec<Vec<IncidentOfAService>> = stream::iter(services)
        .map(|service| async move {
            let incidents = client.incidents(&service.id, decided).await?;
            Ok::<_, anyhow::Error>(
                incidents
                    .into_iter()
                    .map(|incident| IncidentOfAService {
                        service: Some(service.slug.clone()),
                        incident,
                    })
                    .collect(),
            )
        })
        .buffered(history::SERVICES_AT_ONCE)
        .try_collect()
        .await?;
    let mut incidents: Vec<IncidentOfAService> = found.into_iter().flatten().collect();
    incidents.sort_by(|one, other| other.incident.last_seen_at.cmp(&one.incident.last_seen_at));
    Ok(incidents)
}

pub async fn incidents(
    client: &ApiClient,
    project_reference: &str,
    service_reference: Option<&str>,
    decided: bool,
    limit: usize,
    format: Format,
) -> Result<()> {
    let mut incidents = match service_reference {
        Some(service_reference) => {
            let (_, found) = client.locate(project_reference, service_reference).await?;
            client
                .incidents(&found.id, decided)
                .await?
                .into_iter()
                .map(|incident| IncidentOfAService {
                    service: None,
                    incident,
                })
                .collect()
        }
        None => incidents_of_every_service(client, project_reference, decided).await?,
    };
    let total = incidents.len();
    if limit > 0 && total > limit {
        incidents.truncate(limit);
        format.notice(
            limit,
            &format!("hay {total} incidentes y estos son los primeros"),
            "--limit 0",
        );
    }

    if format.answered_in_json(&incidents) {
        return Ok(());
    }

    let mut table = Table::new(&["veces", "nivel", "qué falla", "última vez", "estado", "id"]);

    for IncidentOfAService { service, incident } in &incidents {
        let level = match incident.level.as_str() {
            "error" => theme::danger(),
            _ => theme::warning(),
        };

        table.push(vec![
            Cell::plain(incident.occurrences.to_string()),
            Cell::styled(incident.level.clone(), level),
            Cell::plain(truncate(
                &service.as_ref().map_or_else(
                    || incident.shape.clone(),
                    |service| format!("{service}: {}", incident.shape),
                ),
                60,
            )),
            Cell::plain(time::when(&incident.last_seen_at)),
            Cell::styled(
                incident.status.clone(),
                match incident.status.as_str() {
                    "open" => theme::danger(),
                    "investigating" | "fixProposed" => theme::accent(),
                    _ => theme::muted(),
                },
            ),
            Cell::styled(incident.id.clone(), theme::muted()),
        ]);
    }

    table.print();
    Ok(())
}

pub async fn autofix(client: &ApiClient, args: AutofixArgs, format: Format) -> Result<()> {
    let (_, found) = client.locate(&args.project, &args.service).await?;

    let changes = AutofixPatch {
        mode: args.mode,
        agent_service_environment_id: args.agent,
        model: args.model,
        minimum_occurrences: args.min_occurrences,
        daily_limit: args.daily_limit,
    };
    if !changes.is_empty() {
        let settings = client.set_autofix(&found.id, &changes).await?;
        if format.answered_in_json(&settings) {
            return Ok(());
        }
        println!(
            "  {} ajustes guardados",
            theme::CHECK.style(theme::success())
        );
    }

    let runs = client.autofix_runs(&found.id).await?;

    if format.answered_in_json(&runs) {
        return Ok(());
    }

    let mut table = Table::new(&["estado", "paso", "coste", "pull request", "cuándo"]);

    for run in &runs {
        table.push(vec![
            Cell::styled(
                run.status.clone(),
                match run.status.as_str() {
                    "succeeded" => theme::success(),
                    "running" => theme::accent(),
                    "notReproducible" => theme::warning(),
                    _ => theme::danger(),
                },
            ),
            Cell::plain(run.step.clone()),
            Cell::plain(format!(
                "{} €",
                number::decimal(run.cost_micros as f64 / 1_000_000.0, 2)
            )),
            Cell::plain(run.pull_request_url.clone().unwrap_or_default()),
            Cell::plain(time::when(&run.started_at)),
        ]);
    }

    table.print();
    Ok(())
}

pub async fn decide_incident(
    client: &ApiClient,
    incident_id: &str,
    status: &str,
    format: Format,
) -> Result<()> {
    let incident = client.decide_incident(incident_id, status).await?;

    if format.answered_in_json(&incident) {
        return Ok(());
    }

    println!(
        "  {} incidencia {} ({})",
        theme::CHECK.style(theme::success()),
        incident.status,
        truncate(&incident.shape, 60)
    );
    Ok(())
}

pub async fn fix_incident(client: &ApiClient, incident_id: &str, format: Format) -> Result<()> {
    let run = client.fix_incident(incident_id).await?;

    if format.answered_in_json(&run) {
        return Ok(());
    }

    println!(
        "  {} arreglando ({}); sigue con `fundaia autofix`",
        theme::CHECK.style(theme::success()),
        run.id
    );
    Ok(())
}
