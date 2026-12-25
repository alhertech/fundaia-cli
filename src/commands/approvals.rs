use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::output::Format;
use crate::render::table::{short_sha, Cell, Table};
use crate::render::{theme, time};

pub async fn approvals(
    client: &ApiClient,
    project_reference: &str,
    service_reference: Option<&str>,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;

    let approvals = match service_reference {
        None => client.project_approvals(&project.id).await?,
        Some(reference) => {
            let found = client.find_service(&project.id, reference).await?;
            client.service_approvals(&found.id).await?
        }
    };

    if format.answered_in_json(&approvals) {
        return Ok(());
    }

    if approvals.is_empty() {
        println!("  {}", "nada esperando aprobación".style(theme::muted()));
        return Ok(());
    }

    let mut table = Table::new(&["commit", "autor", "por qué", "estado", "cuándo", "id"]);

    for approval in &approvals {
        table.push(vec![
            Cell::plain(short_sha(&approval.commit_sha)),
            Cell::plain(
                approval
                    .author_login
                    .clone()
                    .map(|login| format!("@{login}"))
                    .unwrap_or_default(),
            ),
            Cell::plain(reason_label(&approval.reason).to_string()),
            Cell::styled(
                approval.state.clone(),
                match approval.state.as_str() {
                    "pending" => theme::warning(),
                    "approved" => theme::success(),
                    "rejected" => theme::danger(),
                    _ => theme::muted(),
                },
            ),
            Cell::plain(time::when(&approval.requested_at)),
            Cell::styled(approval.id.clone(), theme::muted()),
        ]);
    }

    table.print();
    println!();
    println!(
        "  {}",
        "fundaia approve <id> despliega; fundaia reject <id> lo descarta para siempre"
            .style(theme::muted())
    );
    Ok(())
}

fn reason_label(reason: &str) -> &str {
    match reason {
        "outside-workspace" => "no está en el espacio",
        "unlinked-commit" => "sin cuenta de GitHub",
        "unverifiable" => "no se pudo comprobar",
        other => other,
    }
}

pub async fn approve_deployment(
    client: &ApiClient,
    approval_id: &str,
    format: Format,
) -> Result<()> {
    let deployment = client.approve_deployment(approval_id).await?;

    if format.answered_in_json(&deployment) {
        return Ok(());
    }

    println!(
        "  {} aprobado, despliegue #{}; sigue con `fundaia logs`",
        theme::CHECK.style(theme::success()),
        deployment.number
    );
    Ok(())
}

pub async fn reject_deployment(
    client: &ApiClient,
    approval_id: &str,
    format: Format,
) -> Result<()> {
    let answer = client.reject_deployment(approval_id).await?;

    if format.answered_in_json(&answer) {
        return Ok(());
    }

    println!(
        "  {} rechazado, así que ese commit no se desplegará",
        theme::CHECK.style(theme::success())
    );
    Ok(())
}
