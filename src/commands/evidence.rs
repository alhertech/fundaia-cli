use anyhow::Result;
use owo_colors::OwoColorize;
use serde::Serialize;
use serde_json::{json, Value};

use crate::api::client::{ApiClient, LogFilter};
use crate::api::models::{Deployment, Incident, Service, UsageSample};
use crate::commands::deploy::{failed_step, StepLog};
use crate::commands::insights::print_diagnosis;
use crate::commands::next::with_commands;
use crate::output::Format;
use crate::render::logs::{render_line, LineFormat};
use crate::render::table::truncate;
use crate::render::time::when;
use crate::render::{sanitise, theme};

const DEPLOYMENTS: usize = 5;
const RUNTIME_LINES: usize = 30;
const INCIDENTS: usize = 5;
const LONGEST_MESSAGE: usize = 300;
const MINUTES: u32 = 60;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Evidence {
    service: Service,
    deployments: Vec<Deployment>,
    log: Option<StepLog>,
    incidents: Vec<Value>,
    incidents_total: usize,
    usage: Option<Value>,
}

pub async fn gather(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let (diagnosis, (deployments, log), incidents, usage) = tokio::try_join!(
        client.diagnosis(&service.id),
        history_and_log(client, &service.id),
        client.incidents(&service.id, false),
        client.usage(&service.id, MINUTES),
    )?;
    let evidence = Evidence {
        service,
        deployments,
        log,
        incidents_total: incidents.len(),
        incidents: incidents.iter().take(INCIDENTS).map(brief).collect(),
        usage: summary_of(&usage),
    };

    if format.is_json() {
        let mut answer = with_commands(diagnosis.raw, client.environment());
        answer["evidence"] = json!(evidence);
        format.emit(&answer);
        return Ok(());
    }

    print_diagnosis(
        &evidence.service.name,
        &diagnosis.body.diagnosis,
        client.environment(),
    );
    print_evidence(&evidence);
    Ok(())
}

async fn history_and_log(
    client: &ApiClient,
    service_environment_id: &str,
) -> Result<(Vec<Deployment>, Option<StepLog>)> {
    let deployments = client
        .newest_deployments(service_environment_id, DEPLOYMENTS)
        .await?;
    let Some(newest) = deployments.first() else {
        return Ok((deployments, None));
    };
    if newest.status == "failed" {
        let detail = client.deployment(&newest.id).await?;
        let log = failed_step(client, &detail).await;
        return Ok((deployments, log));
    }
    let filter = LogFilter {
        tail: Some(RUNTIME_LINES),
        ..LogFilter::default()
    };
    let lines = client.read_log(&newest.id, 0, filter).await?;
    Ok((deployments, Some(StepLog { step: None, lines })))
}

fn brief(incident: &Incident) -> Value {
    json!({
        "id": incident.id,
        "level": incident.level,
        "occurrences": incident.occurrences,
        "lastSeenAt": incident.last_seen_at,
        "status": incident.status,
        "message": truncate(&incident.shape, LONGEST_MESSAGE),
    })
}

fn summary_of(samples: &[UsageSample]) -> Option<Value> {
    let latest = samples.iter().max_by(|one, other| one.at.cmp(&other.at))?;
    Some(json!({
        "minutes": MINUTES,
        "latest": latest,
        "peakMemoryBytes": samples.iter().map(|sample| sample.memory_bytes).max(),
        "peakCpuMillicores": samples.iter().map(|sample| sample.cpu_millicores).max(),
    }))
}

fn print_evidence(evidence: &Evidence) {
    println!("  {}", "Últimos despliegues".style(theme::strong()));
    for deployment in &evidence.deployments {
        println!(
            "    #{} {} {}",
            deployment.number,
            deployment
                .status
                .style(theme::deployment_status_style(&deployment.status)),
            when(&deployment.created_at).style(theme::muted()),
        );
    }
    if evidence.incidents_total > 0 {
        println!();
        println!(
            "  {}",
            format!("Incidentes ({})", evidence.incidents_total).style(theme::strong())
        );
        for incident in &evidence.incidents {
            println!(
                "    {} {}",
                format!("{}×", incident["occurrences"]).style(theme::muted()),
                truncate(
                    &sanitise::plain(incident["message"].as_str().unwrap_or_default()),
                    90
                )
            );
        }
    }
    if let Some(log) = &evidence.log {
        let title = log.step.as_ref().map_or_else(
            || "Últimas líneas".to_owned(),
            |step| format!("Últimas líneas del paso {step}"),
        );
        println!();
        println!("  {}", title.style(theme::strong()));
        for line in &log.lines {
            println!("    {}", render_line(line, LineFormat::plain()));
        }
    }
    println!();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(at: &str, memory_bytes: u64) -> UsageSample {
        UsageSample {
            at: at.to_owned(),
            cpu_millicores: 10,
            memory_bytes,
            memory_limit_bytes: 1_000,
        }
    }

    #[test]
    fn it_should_keep_the_peak_even_when_it_is_not_the_latest() {
        let samples = [
            sample("2026-12-25T10:00:00Z", 900),
            sample("2026-12-25T10:01:00Z", 100),
        ];
        assert_eq!(
            summary_of(&samples).map(|usage| usage["peakMemoryBytes"].clone()),
            Some(json!(900))
        );
    }

    #[test]
    fn it_should_say_nothing_of_a_service_nobody_sampled() {
        assert_eq!(summary_of(&[]), None);
    }
}
