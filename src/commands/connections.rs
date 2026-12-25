use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::output::Format;
use crate::render::theme;

pub async fn connect(
    client: &ApiClient,
    project_reference: &str,
    consumer_reference: &str,
    provider_reference: &str,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let pair = client
        .find_services(&project.id, &[consumer_reference, provider_reference])
        .await?;
    let (consumer, provider) = (&pair[0], &pair[1]);

    let connection = client.connect(&consumer.id, &provider.id).await?;

    println!(
        "  {} {} {} {}",
        theme::CHECK.style(theme::success()),
        consumer.name.style(theme::strong()),
        theme::ARROW.style(theme::muted()),
        connection.provider_name.style(theme::strong()),
    );
    println!("  {}", connection.summary.style(theme::muted()));

    for key in &connection.keys {
        println!("    {} {}", "+".style(theme::success()), key);
    }

    Ok(())
}

pub async fn candidates(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let candidates = client.candidates(&service.id).await?;

    if format.answered_in_json(&candidates) {
        return Ok(());
    }

    if candidates.is_empty() {
        println!("No hay nada a lo que `{}` pueda conectarse.", service.name);
        return Ok(());
    }

    for candidate in &candidates {
        println!(
            "  {} {}",
            candidate.name.style(theme::strong()),
            candidate.summary.style(theme::muted()),
        );
    }

    Ok(())
}

pub async fn disconnect(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    provider_reference: &str,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let pair = client
        .find_services(&project.id, &[service_reference, provider_reference])
        .await?;
    let (consumer, provider) = (&pair[0], &pair[1]);

    let removed = client.disconnect(&consumer.id, &provider.id).await?;

    println!(
        "  {} {} ya no lee nada de {}",
        theme::CHECK.style(theme::success()),
        consumer.name.style(theme::strong()),
        provider.name.style(theme::strong()),
    );
    println!(
        "  {}",
        format!(
            "{} variables retiradas ({})",
            removed.len(),
            removed.join(", ")
        )
        .style(theme::muted()),
    );
    println!(
        "  {}",
        "Despliega el consumidor para que deje de recibirlas.".style(theme::muted()),
    );

    Ok(())
}
