use std::time::Duration;

use anyhow::Result;
use owo_colors::OwoColorize;
use serde::Serialize;

use self::cli::{DeployArgs, RedeployArgs, RollbackArgs};
use crate::api::client::{ApiClient, LogFilter};
use crate::api::models::{Deployment, DeploymentDetail, LogLine};
use crate::exit::{DeploymentFailed, Refused};
use crate::output::Format;
use crate::render::logs::{render_line, LineFormat};
use crate::render::pipeline::PipelineView;
use crate::render::theme;
use crate::render::time::elapsed;

pub mod cli;

const LINES_OF_A_FAILURE: usize = 40;

pub async fn run(client: &ApiClient, args: &DeployArgs, format: Format) -> Result<()> {
    let client = &args.release.applied_to(client);
    let (project, service) = client.locate(&args.project, &args.service).await?;

    let deployment = if args.restart {
        client.restart(&service.id).await?
    } else if args.no_cache {
        client.deploy_without_cache(&service.id).await?
    } else {
        client.deploy(&service.id).await?
    };

    if format.is_json() {
        if args.detach {
            format.emit(&deployment);
            return Ok(());
        }
        return watch_json(client, &deployment, format).await;
    }

    println!();
    println!(
        "  {} {} {} despliegue #{}{}",
        theme::ARROW.style(theme::accent()),
        project.name.style(theme::muted()),
        service.name.style(theme::strong()),
        deployment.number.style(theme::strong()),
        if deployment.no_cache {
            ", sin caché".style(theme::muted()).to_string()
        } else {
            String::new()
        },
    );
    println!();

    if args.detach {
        println!(
            "  {}",
            format!(
                "Sigue el progreso con fundaia logs {} {}",
                project.slug, service.slug
            )
            .style(theme::muted()),
        );
        return Ok(());
    }

    watch(client, &deployment).await
}

pub async fn redeploy(client: &ApiClient, args: &RedeployArgs, format: Format) -> Result<()> {
    let client = &args.release.applied_to(client);
    go_back(
        client,
        &args.project,
        &args.service,
        args.number,
        Back::Rebuild,
        format,
    )
    .await
}

pub async fn rollback(client: &ApiClient, args: &RollbackArgs, format: Format) -> Result<()> {
    let client = &args.protected.applied_to(client);
    go_back(
        client,
        &args.project,
        &args.service,
        args.number,
        Back::Reuse,
        format,
    )
    .await
}

#[derive(Clone, Copy)]
enum Back {
    Rebuild,
    Reuse,
}

async fn go_back(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    number: u32,
    back: Back,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let deployments = client.deployments(&service.id).await?;
    let target = numbered(&deployments, number, &service.name)?;

    let started = match back {
        Back::Rebuild => client.redeploy(&target.id).await?,
        Back::Reuse => client.rollback(&target.id).await?,
    };

    if format.is_json() {
        return watch_json(client, &started, format).await;
    }

    println!();
    match back {
        Back::Rebuild => println!(
            "  {} Reconstruyendo el commit de #{} en {}",
            theme::ARROW.style(theme::accent()),
            number.style(theme::strong()),
            service.name.style(theme::strong()),
        ),
        Back::Reuse => println!(
            "  {} Volviendo {} a #{}",
            theme::ARROW.style(theme::accent()),
            service.name.style(theme::strong()),
            number.style(theme::strong()),
        ),
    }
    println!();

    watch(client, &started).await
}

fn numbered<'a>(
    deployments: &'a [Deployment],
    number: u32,
    service_name: &str,
) -> Result<&'a Deployment> {
    deployments
        .iter()
        .find(|deployment| deployment.number == number)
        .ok_or_else(|| {
            Refused::not_found(format!("`{service_name}` has no deployment #{number}")).into()
        })
}

pub async fn cancel(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    number: Option<u32>,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    let deployments = client.deployments(&service.id).await?;
    let target = deployment_to_cancel(&deployments, number, &service.name)?;
    let detail = client.cancel(&target.id).await?;

    if format.is_json() {
        emit_detail(&detail, None, format);
        return Ok(());
    }

    println!();
    println!(
        "  {} Despliegue #{} de {} cancelado, y lo que estaba sirviendo sigue en pie",
        theme::CHECK.style(theme::success()),
        detail.deployment.number.style(theme::strong()),
        service.name.style(theme::strong()),
    );
    println!();

    Ok(())
}

fn deployment_to_cancel<'a>(
    deployments: &'a [Deployment],
    number: Option<u32>,
    service_name: &str,
) -> Result<&'a Deployment> {
    match number {
        Some(wanted) => numbered(deployments, wanted, service_name),
        None => deployments
            .iter()
            .find(|deployment| is_in_flight(&deployment.status))
            .ok_or_else(|| {
                Refused::conflict(format!("`{service_name}` has no deployment in flight")).into()
            }),
    }
}

fn is_in_flight(status: &str) -> bool {
    matches!(status, "queued" | "building" | "deploying")
}

pub async fn watch(client: &ApiClient, deployment: &Deployment) -> Result<()> {
    let interactive = std::io::IsTerminal::is_terminal(&std::io::stdout());
    let mut view = PipelineView::new(interactive);

    let logs = tokio::spawn({
        let client = client.clone();
        let deployment_id = deployment.id.clone();
        async move { stream_logs(&client, &deployment_id).await }
    });

    let outcome = poll_pipeline(client, &deployment.id, &mut view).await;

    logs.abort();

    outcome
}

pub async fn watch_json(client: &ApiClient, deployment: &Deployment, format: Format) -> Result<()> {
    loop {
        let detail = client.deployment(&deployment.id).await?;

        if detail.pipeline.finished {
            if detail.pipeline.succeeded {
                emit_detail(&detail, None, format);
                return Ok(());
            }
            let log = failed_step(client, &detail).await;
            emit_detail(&detail, log.as_ref(), format);
            return Err(failed(&detail.deployment));
        }

        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

async fn poll_pipeline(
    client: &ApiClient,
    deployment_id: &str,
    view: &mut PipelineView,
) -> Result<()> {
    loop {
        let detail = client.deployment(deployment_id).await?;

        if detail.pipeline.finished {
            view.finish(&detail.pipeline);
            return report(&detail.deployment, detail.pipeline.succeeded);
        }

        view.draw(&detail.pipeline);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

fn report(deployment: &Deployment, succeeded: bool) -> Result<()> {
    let elapsed = elapsed(&deployment.created_at, deployment.finished_at.as_deref());

    println!();

    if succeeded {
        println!(
            "  {} Despliegue #{} en marcha en {}",
            theme::CHECK.style(theme::success()),
            deployment.number,
            elapsed.style(theme::strong()),
        );
        println!();
        return Ok(());
    }

    println!(
        "  {} Despliegue #{} ha fallado tras {}",
        theme::CROSS.style(theme::danger()),
        deployment.number,
        elapsed,
    );
    println!();

    Err(failed(deployment))
}

fn failed(deployment: &Deployment) -> anyhow::Error {
    DeploymentFailed(
        deployment
            .failure_message
            .clone()
            .unwrap_or_else(|| "the deployment failed".to_owned()),
    )
    .into()
}

#[derive(Serialize)]
pub struct StepLog {
    pub step: Option<String>,
    pub lines: Vec<LogLine>,
}

pub async fn failed_step(client: &ApiClient, detail: &DeploymentDetail) -> Option<StepLog> {
    let step = detail
        .pipeline
        .stages
        .iter()
        .find(|stage| stage.state == "failed")
        .map(|stage| stage.id.clone());
    let lines = client
        .read_log(
            &detail.deployment.id,
            0,
            LogFilter {
                stage: step.as_deref(),
                tail: Some(LINES_OF_A_FAILURE),
                ..LogFilter::default()
            },
        )
        .await
        .ok()?;
    Some(StepLog { step, lines })
}

fn emit_detail(detail: &DeploymentDetail, log: Option<&StepLog>, format: Format) {
    let mut answer = serde_json::json!({
        "deployment": detail.deployment,
        "pipeline": detail.pipeline,
    });
    if let Some(log) = log {
        answer["log"] = serde_json::json!(log);
    }
    format.emit(&answer);
}

async fn stream_logs(client: &ApiClient, deployment_id: &str) -> Result<()> {
    client
        .stream_log(deployment_id, 0, None, |line| {
            println!("  {}", render_line(&line, LineFormat::plain()));
        })
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn deployment(number: u32, status: &str) -> Deployment {
        Deployment {
            id: format!("dep_{number}"),
            number,
            status: status.into(),
            trigger: "manual".into(),
            commit_sha: None,
            commit_subject: None,
            failure_message: None,
            created_at: "2026-09-05T10:00:00.000Z".into(),
            finished_at: None,
            no_cache: false,
        }
    }

    #[test]
    fn it_should_pick_the_deployment_in_flight_when_no_number_is_given() {
        let history = [deployment(3, "building"), deployment(2, "active")];
        assert_eq!(
            deployment_to_cancel(&history, None, "api").unwrap().number,
            3
        );
    }

    #[test]
    fn it_should_pick_the_deployment_somebody_numbered() {
        let history = [deployment(3, "building"), deployment(2, "active")];
        assert_eq!(
            deployment_to_cancel(&history, Some(2), "api")
                .unwrap()
                .number,
            2
        );
    }

    #[test]
    fn it_should_refuse_when_nothing_is_in_flight() {
        let history = [deployment(2, "active"), deployment(1, "superseded")];
        assert!(deployment_to_cancel(&history, None, "api").is_err());
    }

    #[test]
    fn it_should_refuse_a_number_the_service_never_had() {
        let history = [deployment(1, "active")];
        assert!(deployment_to_cancel(&history, Some(7), "api").is_err());
    }

    #[test]
    fn it_should_exit_three_for_a_number_the_service_never_had() {
        let history = [deployment(1, "active")];
        let refused = numbered(&history, 7, "api").unwrap_err();
        assert_eq!(crate::exit::classify(&refused).code(), 3);
    }

    #[test]
    fn it_should_count_a_queued_deployment_as_in_flight() {
        assert!(is_in_flight("queued"));
    }

    #[test]
    fn it_should_not_count_a_cancelled_deployment_as_in_flight() {
        assert!(!is_in_flight("cancelled"));
    }
}
