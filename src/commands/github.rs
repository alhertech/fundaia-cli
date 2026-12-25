use anyhow::Result;
use clap::Subcommand;

use crate::api::client::ApiClient;
use crate::api::models::{GithubAppInstallation, GithubAppStatus};
use crate::output::Format;
use crate::render::sanitise;

#[derive(Subcommand)]
pub enum GithubCommand {
    /// Whether the platform's GitHub App is installed on your GitHub account.
    ///
    /// Without it the platform cannot clone your repositories. When it is
    /// missing, this prints the page that installs it. A missing App is an
    /// answer, not a failure, so the exit code is 0.
    Status,
}

pub async fn run(client: &ApiClient, command: GithubCommand, format: Format) -> Result<()> {
    match command {
        GithubCommand::Status => status(client, format).await,
    }
}

pub async fn status(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.github_app().await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!("  {}", app_sentence(&answer.body));
    Ok(())
}

fn app_sentence(status: &GithubAppStatus) -> String {
    if !status.configured {
        return "Esta instancia de Fundaia no tiene GitHub App.".to_owned();
    }
    let Some(login) = status.login.as_deref() else {
        return "Tu cuenta no tiene GitHub vinculado.".to_owned();
    };
    let login = sanitise::plain(login);
    if status.installed {
        return format!("La GitHub App de Fundaia está instalada en @{login}.");
    }
    let missing = format!(
        "Falta instalar la GitHub App de Fundaia en @{login} para desplegar tus repositorios"
    );
    match status.install_url.as_deref() {
        Some(url) => format!("{missing}. Instálala desde {}", sanitise::plain(url)),
        None => format!("{missing}."),
    }
}

pub fn install_step(installation: &GithubAppInstallation) -> String {
    let account = sanitise::plain(&installation.account);
    let url = sanitise::plain(&installation.install_url);
    let step = if installation.yours {
        format!(
            "Instala la GitHub App de Fundaia en tu cuenta @{account} desde {url} para que pueda leer el repositorio"
        )
    } else {
        format!(
            "Quien administre @{account} en GitHub tiene que instalar la GitHub App de Fundaia desde {url}"
        )
    };
    format!("Falta un paso. {step}. El despliegue se reintentará solo en cuanto esté instalada.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::CreatedService;

    const INSTALL_PAGE: &str =
        "https://infra.example.test/github/instalar?cuenta=tienda-ejemplo&volver=%2Fproyectos";

    fn status(
        configured: bool,
        login: Option<&str>,
        installed: bool,
        install_url: Option<&str>,
    ) -> GithubAppStatus {
        GithubAppStatus {
            configured,
            login: login.map(str::to_owned),
            installed,
            install_url: install_url.map(str::to_owned),
        }
    }

    fn installation(account: &str, yours: bool) -> GithubAppInstallation {
        GithubAppInstallation {
            account: account.to_owned(),
            yours,
            install_url: INSTALL_PAGE.to_owned(),
        }
    }

    #[test]
    fn it_should_say_the_instance_has_no_github_app() {
        assert_eq!(
            app_sentence(&status(false, Some("ana-ejemplo"), false, None)),
            "Esta instancia de Fundaia no tiene GitHub App."
        );
    }

    #[test]
    fn it_should_say_the_account_has_no_github_linked() {
        assert_eq!(
            app_sentence(&status(true, None, false, None)),
            "Tu cuenta no tiene GitHub vinculado."
        );
    }

    #[test]
    fn it_should_say_the_github_app_is_installed() {
        assert_eq!(
            app_sentence(&status(true, Some("ana-ejemplo"), true, None)),
            "La GitHub App de Fundaia está instalada en @ana-ejemplo."
        );
    }

    #[test]
    fn it_should_point_at_the_install_page_when_the_github_app_is_missing() {
        assert_eq!(
            app_sentence(&status(true, Some("ana-ejemplo"), false, Some(INSTALL_PAGE))),
            format!("Falta instalar la GitHub App de Fundaia en @ana-ejemplo para desplegar tus repositorios. Instálala desde {INSTALL_PAGE}")
        );
    }

    #[test]
    fn it_should_say_the_github_app_is_missing_even_without_an_install_page() {
        assert_eq!(
            app_sentence(&status(true, Some("ana-ejemplo"), false, None)),
            "Falta instalar la GitHub App de Fundaia en @ana-ejemplo para desplegar tus repositorios."
        );
    }

    #[test]
    fn it_should_strip_escapes_from_the_login_the_server_sent() {
        assert!(!app_sentence(&status(true, Some("\u{1b}[2Jana"), true, None)).contains('\u{1b}'));
    }

    #[test]
    fn it_should_ask_you_to_install_the_github_app_on_your_own_account() {
        assert_eq!(
            install_step(&installation("ana-ejemplo", true)),
            format!("Falta un paso. Instala la GitHub App de Fundaia en tu cuenta @ana-ejemplo desde {INSTALL_PAGE} para que pueda leer el repositorio. El despliegue se reintentará solo en cuanto esté instalada.")
        );
    }

    #[test]
    fn it_should_ask_the_admin_of_another_account_to_install_the_github_app() {
        assert_eq!(
            install_step(&installation("tienda-ejemplo", false)),
            format!("Falta un paso. Quien administre @tienda-ejemplo en GitHub tiene que instalar la GitHub App de Fundaia desde {INSTALL_PAGE}. El despliegue se reintentará solo en cuanto esté instalada.")
        );
    }

    #[test]
    fn it_should_strip_escapes_from_the_account_the_server_sent() {
        assert!(!install_step(&installation("\u{1b}]8;;tienda", false)).contains('\u{1b}'));
    }

    #[test]
    fn it_should_read_the_github_app_step_of_a_created_service() {
        let created: CreatedService = serde_json::from_value(serde_json::json!({
            "serviceId": "svc_1",
            "githubApp": { "account": "tienda-ejemplo", "yours": false, "installUrl": INSTALL_PAGE }
        }))
        .expect("the body carries a GitHub App step");

        assert_eq!(
            created.github_app.map(|step| step.account).as_deref(),
            Some("tienda-ejemplo")
        );
    }

    #[test]
    fn it_should_read_a_null_github_app_step_as_none() {
        let created: CreatedService = serde_json::from_value(serde_json::json!({
            "serviceId": "svc_1",
            "githubApp": null
        }))
        .expect("a null step is a valid body");

        assert!(created.github_app.is_none());
    }

    #[test]
    fn it_should_read_a_body_from_an_older_server_without_the_github_app_step() {
        let created: CreatedService =
            serde_json::from_value(serde_json::json!({ "serviceId": "svc_1" }))
                .expect("an older server sends no step");

        assert!(created.github_app.is_none());
    }

    #[test]
    fn it_should_read_the_github_app_status_with_null_fields() {
        let read: GithubAppStatus = serde_json::from_value(serde_json::json!({
            "configured": true, "login": null, "installed": false, "installUrl": null
        }))
        .expect("nulls are valid in the status");

        assert_eq!(app_sentence(&read), "Tu cuenta no tiene GitHub vinculado.");
    }
}
