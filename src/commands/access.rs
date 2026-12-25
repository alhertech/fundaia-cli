use anyhow::Result;
use clap::Subcommand;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::output::Format;
use crate::render::theme;

#[derive(Subcommand)]
pub enum AccessCommand {
    /// Whether the repository can be read, and who is being asked.
    Status { project: String, service: String },

    /// Email the owner a link that grants read access.
    Request {
        project: String,
        service: String,

        /// The owner's address. Omit to reuse one this space has already used.
        ///
        /// GitHub publishes an address for almost no account, so this is usually
        /// the one thing that has to be typed, because the platform can find out
        /// whose repository it is and never how to reach them.
        #[arg(long)]
        email: Option<String>,
    },
}

pub async fn run(client: &ApiClient, command: AccessCommand, format: Format) -> Result<()> {
    match command {
        AccessCommand::Status { project, service } => {
            repository_access(client, &project, &service, format).await
        }
        AccessCommand::Request {
            project,
            service,
            email,
        } => request_repository_access(client, &project, &service, email.as_deref(), format).await,
    }
}

pub async fn repository_access(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let page = client.repository_access(&service.id).await?;

    if format.answered_in_json(&page) {
        return Ok(());
    }

    let Some(request) = page.request else {
        println!(
            "  {}",
            "el repositorio se lee sin problema".style(theme::muted())
        );
        return Ok(());
    };

    let owner = match &request.owner_name {
        Some(name) => format!("{name} (@{})", request.owner_login),
        None => format!("@{}", request.owner_login),
    };

    println!("  {}", request.repo_full_name.style(theme::strong()));
    println!("  propietario  {owner}");
    println!(
        "  estado       {}",
        request.state.style(match request.state.as_str() {
            "pending" => theme::warning(),
            "sent" => theme::accent(),
            "granted" => theme::success(),
            _ => theme::muted(),
        })
    );

    match (&request.email, request.state.as_str()) {
        (Some(email), "sent") => {
            println!("  enlace       enviado a {email}");
            println!(
                "  {}",
                match request.opened_at {
                    Some(_) => "ya ha abierto el enlace; falta que lo autorice en GitHub",
                    None => "todavía no lo ha abierto",
                }
                .style(theme::muted())
            );
        }
        _ => println!(
            "  {}",
            format!(
                "GitHub no publica su correo. Mándale el enlace con fundaia access request {project_reference} {service_reference} --email <correo>"
            )
            .style(theme::muted())
        ),
    }

    println!();
    println!(
        "  {}",
        "en cuanto lo conceda, el servicio se despliega solo".style(theme::muted())
    );
    Ok(())
}

pub async fn request_repository_access(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    email: Option<&str>,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let sent = client.request_repository_access(&service.id, email).await?;

    if format.answered_in_json(&sent) {
        return Ok(());
    }

    println!(
        "  enlace enviado a {} para leer {}",
        sent.request
            .email
            .clone()
            .unwrap_or_else(|| format!("@{}", sent.request.owner_login))
            .style(theme::strong()),
        sent.request.repo_full_name.style(theme::strong())
    );
    println!("  {}", sent.approve_url.style(theme::muted()));
    println!();
    println!(
        "  {}",
        "ese enlace concede el acceso, así que trátalo como una credencial. El servicio se despliega solo en cuanto lo autorice."
            .style(theme::muted())
    );
    Ok(())
}
