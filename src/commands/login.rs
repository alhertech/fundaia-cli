use std::time::Duration;

use anyhow::{bail, Context, Result};
use clap::Args;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{CollectedAuthorization, StartedAuthorization};
use crate::config::{normalise_url, same_host, Config, Profile};
use crate::output::Format;
use crate::render::theme;

#[derive(Args)]
pub struct LoginArgs {
    /// The instance to sign in to.
    #[arg(long, default_value = "https://infrastructure.fundaia.com")]
    pub url: String,

    /// The name to save it under, one per account, so `--as-profile reservpark`
    /// keeps a second account beside the first.
    #[arg(long, default_value = "default")]
    pub as_profile: String,

    /// Print the address instead of opening it.
    #[arg(long)]
    pub no_browser: bool,
}

#[derive(Args)]
pub struct LogoutArgs {
    #[arg(long)]
    pub profile: Option<String>,
}

pub async fn run(url: &str, profile_name: &str, open_browser: bool) -> Result<()> {
    let base = normalise_url(url);
    let client = ApiClient::new(&base, None)?;

    let started: StartedAuthorization = client
        .post(
            "/api/auth/cli/authorizations",
            &serde_json::json!({
                "clientName": "fundaia",
                "clientHost": machine_name(),
            }),
        )
        .await
        .with_context(|| format!("could not reach {base}"))?;

    println!();
    println!(
        "  {}  {}",
        "Código:".style(theme::muted()),
        started.user_code.style(theme::strong())
    );
    println!(
        "  {}  {}",
        "Página:".style(theme::muted()),
        started.verification_uri.style(theme::accent())
    );
    println!();

    if open_browser && !belongs_to(&started.verification_uri_complete, client.base()) {
        println!(
            "  {}",
            "El servidor ha enviado una página que no es suya; ábrela tú si te fías."
                .style(theme::warning())
        );
    } else if open_browser {
        match open::that_detached(&started.verification_uri_complete) {
            Ok(()) => println!("  {}", "Abriendo el navegador…".style(theme::muted())),
            Err(_) => println!(
                "  {}",
                "Abre esa página para autorizar.".style(theme::muted())
            ),
        }
    } else {
        println!(
            "  {}",
            "Abre esa página para autorizar.".style(theme::muted())
        );
    }

    println!("  {}", "Esperando…".style(theme::muted()));

    let token = wait_for_token(&client, &started).await?;

    let mut config = Config::load()?;
    config.set(
        profile_name,
        Profile {
            url: base.clone(),
            token: token.clone(),
        },
    );
    let current = config.current.clone();
    let path = config.save()?;

    let identity = client.with_token(token).whoami().await.ok().flatten();
    let who = identity
        .map(|principal| principal.display_name)
        .unwrap_or_else(|| "esta instancia".to_owned());

    println!();
    println!(
        "  {} Conectado a {} como {}",
        theme::CHECK.style(theme::success()),
        base.style(theme::strong()),
        who.style(theme::strong())
    );
    println!(
        "  {} {}",
        "Guardado en".style(theme::muted()),
        path.display().style(theme::muted())
    );
    if let Some(hint) = profile_hint(profile_name, current.as_deref()) {
        println!("  {}", hint.style(theme::muted()));
    }
    println!();

    Ok(())
}

fn profile_hint(saved: &str, current: Option<&str>) -> Option<String> {
    match current {
        Some(current) if current != saved => Some(format!(
            "Sigues usando `{current}`. Para usar este perfil, pon `--profile {saved}` en un comando o ejecuta `fundaia use {saved}`."
        )),
        _ => None,
    }
}

fn belongs_to(page: &str, base: &str) -> bool {
    let secure = page.starts_with("https://")
        || (page.starts_with("http://") && base.starts_with("http://"));
    secure && same_host(page, base)
}

const WAIT_LIMIT: Duration = Duration::from_secs(15 * 60);

async fn wait_for_token(client: &ApiClient, started: &StartedAuthorization) -> Result<String> {
    let interval = Duration::from_secs(started.interval_seconds.clamp(1, 60));
    let deadline = tokio::time::Instant::now() + WAIT_LIMIT;

    loop {
        tokio::time::sleep(interval).await;
        if tokio::time::Instant::now() > deadline {
            bail!("nobody authorised the request in time; run `fundaia login` again");
        }

        let collected: CollectedAuthorization = client
            .post(
                "/api/auth/cli/collect",
                &serde_json::json!({ "deviceSecret": started.device_secret }),
            )
            .await?;

        match collected.status.as_str() {
            "pending" => continue,
            "approved" => {
                return collected.token.ok_or_else(|| {
                    anyhow::anyhow!("the server approved the request but sent no token")
                })
            }
            "denied" => bail!("the request was rejected in the browser"),
            "expired" => bail!("the code expired; run `fundaia login` again"),
            other => bail!("the server answered with an unexpected status ({other})"),
        }
    }
}

fn machine_name() -> String {
    hostname::get()
        .ok()
        .and_then(|name| name.into_string().ok())
        .unwrap_or_else(|| "una máquina sin nombre".to_owned())
}

pub async fn whoami(client: &ApiClient, format: Format) -> Result<()> {
    let identity = client.whoami().await?;

    if format.is_json() {
        format.emit(&serde_json::json!({
            "url": client.base(),
            "principal": identity,
        }));
        return Ok(());
    }

    match identity {
        Some(principal) => println!(
            "  {} en {}",
            principal.display_name.style(theme::strong()),
            client.base().style(theme::muted()),
        ),
        None => println!("  No hay sesión."),
    }
    Ok(())
}

pub async fn revoke_session(client: &ApiClient, session_id: &str) -> Result<()> {
    client.revoke_session(session_id).await?;
    println!("Sesión cerrada.");
    Ok(())
}

pub fn logout(profile_name: Option<&str>) -> Result<()> {
    let mut config = Config::load()?;
    let name = profile_name
        .map(str::to_owned)
        .or_else(|| config.current.clone())
        .unwrap_or_else(|| "default".to_owned());

    if config.profiles.remove(&name).is_none() {
        bail!("there is no profile called `{name}`");
    }

    if config.current.as_deref() == Some(name.as_str()) {
        config.current = config.profiles.keys().next().cloned();
    }

    let saved = config.save()?;
    crate::api::foresight::erase(&saved.with_file_name("foresight.json"));

    println!(
        "  {} Perfil `{name}` olvidado en esta máquina.",
        theme::CHECK.style(theme::success())
    );
    println!(
        "  {}",
        "El token sigue siendo válido. Revócalo en la web si quieres retirarlo del todo."
            .style(theme::muted())
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_say_how_to_reach_a_profile_saved_beside_the_current_one() {
        assert!(profile_hint("reservpark", Some("default"))
            .is_some_and(|hint| hint.contains("--profile reservpark")));
    }

    #[test]
    fn it_should_say_nothing_more_when_the_saved_profile_is_the_current_one() {
        assert!(profile_hint("default", Some("default")).is_none());
    }

    #[test]
    fn it_should_open_a_page_on_the_instance_signed_in_to() {
        assert!(belongs_to(
            "https://infra.example/cli/abc",
            "https://infra.example"
        ));
    }

    #[test]
    fn it_should_refuse_a_page_on_another_host() {
        assert!(!belongs_to(
            "https://evil.example/cli/abc",
            "https://infra.example"
        ));
    }

    #[test]
    fn it_should_refuse_a_downgrade_to_plain_http() {
        assert!(!belongs_to(
            "http://infra.example/cli/abc",
            "https://infra.example"
        ));
    }

    #[test]
    fn it_should_refuse_a_scheme_that_is_not_http() {
        assert!(!belongs_to("file:///etc/passwd", "https://infra.example"));
    }
}
