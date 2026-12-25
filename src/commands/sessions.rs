use anyhow::Result;
use clap::Subcommand;

use crate::api::client::ApiClient;
use crate::commands::login;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{theme, time};

#[derive(Subcommand)]
pub enum SessionCommand {
    /// Sign one out, by the id `fundaia sessions` printed.
    ///
    /// The id is the session token's digest rather than the token. Holding it
    /// opens nothing, which is what makes it safe to print in a table.
    Revoke { session_id: String },
}

pub async fn run(
    client: &ApiClient,
    command: Option<SessionCommand>,
    format: Format,
) -> Result<()> {
    match command {
        None => auth_sessions(client, format).await,
        Some(SessionCommand::Revoke { session_id }) => {
            login::revoke_session(client, &session_id).await
        }
    }
}

pub async fn sign_ins(client: &ApiClient, limit: usize, format: Format) -> Result<()> {
    let entries = client.sign_ins(limit).await?;

    if format.answered_in_json(&entries) {
        return Ok(());
    }

    if entries.is_empty() {
        println!("Todavía no hay ningún acceso registrado.");
        return Ok(());
    }

    println!();
    let mut table = Table::new(&["cuándo", "cómo", "resultado", "desde", "dispositivo"]);

    for entry in &entries {
        table.push(vec![
            Cell::styled(time::when(&entry.at), theme::muted()),
            Cell::plain(sign_in_method(&entry.method)),
            Cell::styled(
                sign_in_outcome(&entry.outcome),
                match entry.outcome.as_str() {
                    "succeeded" => theme::success(),
                    "pending" => theme::muted(),
                    "refused" => theme::warning(),
                    _ => theme::danger(),
                },
            ),
            Cell::plain(entry.client_address.clone()),
            Cell::styled(entry.device.clone().unwrap_or_default(), theme::muted()),
        ]);
    }

    table.print();
    println!();
    Ok(())
}

pub async fn auth_sessions(client: &ApiClient, format: Format) -> Result<()> {
    let sessions = client.auth_sessions().await?;

    if format.answered_in_json(&sessions) {
        return Ok(());
    }

    if sessions.is_empty() {
        println!("No hay ninguna sesión abierta.");
        return Ok(());
    }

    println!();
    let mut table = Table::new(&["id", "dispositivo", "desde", "activa", ""]);

    for session in &sessions {
        table.push(vec![
            Cell::styled(
                session.id.chars().take(12).collect::<String>(),
                theme::muted(),
            ),
            Cell::plain(session.device.clone().unwrap_or_default()),
            Cell::plain(session.client_address.clone().unwrap_or_default()),
            Cell::styled(time::when(&session.last_seen_at), theme::muted()),
            Cell::styled(
                if session.current {
                    "esta".to_string()
                } else if session.pending {
                    "sin verificar".to_string()
                } else {
                    String::new()
                },
                theme::accent(),
            ),
        ]);
    }

    table.print();
    println!();
    Ok(())
}

pub fn sign_in_method(method: &str) -> String {
    match method {
        "github" => "GitHub",
        "google" => "Google",
        "passkey" => "passkey",
        "totp" => "código",
        "recovery-code" => "recuperación",
        "api-token" => "token",
        "cli-approval" => "terminal",
        other => other,
    }
    .to_string()
}

pub fn sign_in_outcome(outcome: &str) -> String {
    match outcome {
        "succeeded" => "entró",
        "pending" => "a medias",
        "refused" => "rechazado",
        "failed" => "falló",
        other => other,
    }
    .to_string()
}
