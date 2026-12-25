use anyhow::{bail, Context, Result};
use owo_colors::OwoColorize;

use self::cli::ImportArgs;
use crate::api::client::{ApiClient, ApiError, ComposeDraft};
use crate::api::models::{
    ClaudeCodeSetupRequest, ComposeImport, NewService, PlacedStack, StacksPage,
};
use crate::commands::creation::cli::NewArgs;
use crate::commands::{environments, github};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::{sanitise, theme};

pub mod cli;

pub fn is_compose(path: &str, text: &str) -> bool {
    let lower = path.to_lowercase();
    if lower.ends_with(".yml") || lower.ends_with(".yaml") {
        return true;
    }
    if lower.ends_with(".json") {
        return false;
    }
    !text.trim_start().starts_with('{')
}

async fn import_compose(
    client: &ApiClient,
    args: &ImportArgs,
    text: &str,
    format: Format,
) -> Result<()> {
    let workspace = match args.workspace.as_deref() {
        Some(reference) => Some(client.find_workspace(Some(reference)).await?.id),
        None => None,
    };
    let project = match args.project.as_deref() {
        Some(reference) => Some(client.find_project(reference).await?.id),
        None => None,
    };
    let answer = client
        .import_compose(&ComposeDraft {
            compose: text,
            name: args.name.as_deref(),
            workspace_id: workspace.as_deref(),
            project_id: project.as_deref(),
            repository: args.repo.as_deref(),
            branch: args.branch.as_deref(),
            deploy: args.deploy,
        })
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print_compose(&answer.body);
    Ok(())
}

fn print_compose(result: &ComposeImport) {
    println!();
    println!(
        "  {} {} {} {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&result.project.name).style(theme::strong()),
        if result.created_project {
            "creado desde el docker-compose"
        } else {
            "recibe los servicios del docker-compose"
        },
        format!("({})", sanitise::plain(&result.environment.name)).style(theme::muted()),
    );

    for service in &result.services {
        let (mark, word) = match service.status.as_str() {
            "deploying" => (
                theme::CHECK.style(theme::success()).to_string(),
                "desplegando",
            ),
            "created" => (theme::CHECK.style(theme::success()).to_string(), "creado"),
            _ => (theme::CROSS.style(theme::danger()).to_string(), "omitido"),
        };
        println!(
            "    {mark} {} {}",
            sanitise::plain(&service.name).style(theme::strong()),
            word.style(theme::muted())
        );
        if let Some(host) = &service.host {
            println!(
                "        {} https://{}",
                theme::ARROW.style(theme::muted()),
                sanitise::plain(host)
            );
        }
        if let Some(reason) = &service.reason {
            println!("        {}", sanitise::plain(reason).style(theme::muted()));
        }
        for note in &service.notes {
            println!("        {}", sanitise::plain(note).style(theme::muted()));
        }
    }

    if !result.pending_variables.is_empty() {
        println!();
        println!("  El docker-compose no resuelve estas variables.");
        for pending in &result.pending_variables {
            println!(
                "    {}",
                format!(
                    "fundaia vars set {} {} {} …",
                    result.project.slug,
                    sanitise::plain(&pending.service),
                    sanitise::plain(&pending.key)
                )
                .style(theme::muted())
            );
        }
    }
    println!();
}

pub async fn list_stacks(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.stacks().await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print_stacks(&answer.body);
    Ok(())
}

fn print_stacks(page: &StacksPage) {
    for stack in &page.stacks {
        println!();
        println!(
            "  {}  {}  {}",
            stack.key.style(theme::accent()),
            sanitise::plain(&stack.display_name).style(theme::strong()),
            format!("{} MB", stack.memory_mb).style(theme::muted()),
        );
        println!(
            "      {}",
            sanitise::plain(&stack.summary).style(theme::muted())
        );
        let members: Vec<String> = stack
            .services
            .iter()
            .map(|member| {
                let name = sanitise::plain(&member.name);
                if member.public {
                    format!("{name} (público)")
                } else {
                    name
                }
            })
            .collect();
        println!("      {}", members.join(", "));
    }
    println!();
}

pub struct StackRequest<'a> {
    pub key: &'a str,
    pub project: Option<&'a str>,
    pub name: Option<&'a str>,
    pub workspace: Option<&'a str>,
    pub deploy: bool,
}

pub async fn add_stack(
    client: &ApiClient,
    request: StackRequest<'_>,
    format: Format,
) -> Result<()> {
    let answer = match request.project {
        Some(reference) => {
            let project = client.find_project(reference).await?;
            client
                .add_stack(&project.id, request.key, request.deploy)
                .await?
        }
        None => {
            let workspace = match request.workspace {
                Some(reference) => Some(client.find_workspace(Some(reference)).await?.id),
                None => None,
            };
            client
                .create_from_stack(
                    request.key,
                    request.name,
                    workspace.as_deref(),
                    request.deploy,
                )
                .await?
        }
    };

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print_stack(&answer.body);
    Ok(())
}

fn print_stack(placed: &PlacedStack) {
    println!();
    println!(
        "  {} {} en {} {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&placed.stack.display_name).style(theme::strong()),
        sanitise::plain(&placed.project.name).style(theme::strong()),
        format!("({})", sanitise::plain(&placed.environment.name)).style(theme::muted()),
    );
    for service in &placed.services {
        let word = if service.status == "deploying" {
            "desplegando"
        } else {
            "creado"
        };
        println!(
            "    {} {} {}",
            theme::CHECK.style(theme::success()),
            sanitise::plain(&service.name),
            word.style(theme::muted())
        );
        if let Some(reason) = &service.reason {
            println!("        {}", sanitise::plain(reason).style(theme::muted()));
        }
        for note in &service.notes {
            println!("        {}", sanitise::plain(note).style(theme::muted()));
        }
    }
    if let Some(host) = &placed.host {
        println!(
            "    {} https://{}",
            theme::ARROW.style(theme::muted()),
            sanitise::plain(host)
        );
    }
    if !placed.stack.sign_in.is_empty() {
        println!(
            "    {}",
            sanitise::plain(&placed.stack.sign_in).style(theme::muted())
        );
    }
    println!();
}

pub async fn duplicate(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    name: &str,
    deploy: bool,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let answer = client.duplicate_service(&service.id, name, deploy).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!();
    environments::copies(std::slice::from_ref(&answer.body.service));
    println!();
    Ok(())
}

pub async fn import(client: &ApiClient, args: &ImportArgs, format: Format) -> Result<()> {
    let text = std::fs::read_to_string(&args.file)
        .with_context(|| format!("could not read {}", args.file))?;
    if is_compose(&args.file, &text) {
        import_compose(client, args, &text, format).await
    } else {
        import_manifest(client, args, &text, format).await
    }
}

async fn import_manifest(
    client: &ApiClient,
    args: &ImportArgs,
    text: &str,
    format: Format,
) -> Result<()> {
    let manifest: serde_json::Value = serde_json::from_str(text).map_err(|_| {
        Refused::invalid(format!(
            "{} no es JSON. Exporta el proyecto de nuevo",
            args.file
        ))
    })?;
    let workspace = match args.workspace.as_deref() {
        Some(reference) => Some(client.find_workspace(Some(reference)).await?.id),
        None => None,
    };
    let answer = client
        .import_project(
            &manifest,
            args.name.as_deref(),
            workspace.as_deref(),
            args.deploy,
        )
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let result = &answer.body;
    println!(
        "  {} {} importado",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&result.project.name).style(theme::strong())
    );
    for service in &result.services {
        let mark = if service.status == "skipped" {
            theme::CROSS.style(theme::danger()).to_string()
        } else {
            theme::CHECK.style(theme::success()).to_string()
        };
        let why = service
            .reason
            .as_deref()
            .map(|reason| format!(": {}", sanitise::plain(reason)))
            .unwrap_or_default();
        println!(
            "    {mark} {}{}",
            sanitise::plain(&service.name),
            why.style(theme::muted())
        );
        for note in &service.notes {
            println!("        {}", sanitise::plain(note).style(theme::muted()));
        }
    }
    if !result.missing_secrets.is_empty() {
        println!();
        println!("  El manifiesto no lleva estos secretos.");
        for missing in &result.missing_secrets {
            let command = match &missing.service {
                Some(service) => format!(
                    "fundaia vars set {} {} {} … --secret",
                    result.project.slug,
                    sanitise::plain(service),
                    sanitise::plain(&missing.key)
                ),
                None => format!(
                    "fundaia shared set {} {} … --secret",
                    result.project.slug,
                    sanitise::plain(&missing.key)
                ),
            };
            println!("    {}", command.style(theme::muted()));
        }
    }
    Ok(())
}

pub async fn create_service(client: &ApiClient, args: &NewArgs, format: Format) -> Result<()> {
    let project = client.find_project(&args.project).await?;

    let source_kind = match (
        args.repo.as_deref(),
        args.image.as_deref(),
        args.template.as_deref(),
        args.upload,
    ) {
        (Some(_), None, None, false) => "github",
        (None, Some(_), None, false) => "image",
        (None, None, Some(_), false) => "template",
        (None, None, None, true) => "upload",
        (None, None, None, false) => {
            bail!("say where it comes from with --repo, --image, --template or --upload")
        }
        _ => bail!("--repo, --image, --template and --upload are alternatives, not a set"),
    };

    let providers = client
        .find_services(&project.id, &args.connect_to)
        .await?
        .into_iter()
        .map(|provider| provider.id)
        .collect();

    let setup_token = match (args.setup_token.as_deref(), args.template.as_deref()) {
        (Some(token), _) => Some(token.to_owned()),
        (None, Some(key)) => ask_setup_token(client, key, format).await?,
        (None, None) => None,
    };

    let draft = NewService {
        name: args.name.to_owned(),
        source_kind: source_kind.to_owned(),
        repo_full_name: args.repo.as_deref().map(str::to_owned),
        branch: args.repo.as_deref().map(|_| args.branch.to_owned()),
        image: args.image.as_deref().map(str::to_owned),
        template_key: args.template.as_deref().map(str::to_owned),
        kind: args.template.as_deref().map(|_| "database".to_owned()),
        connect_to: providers,
        deploy_now: args.no_deploy.then_some(false),
        claude: (setup_token.is_some()
            || args.model.as_deref().is_some()
            || args.effort.as_deref().is_some())
        .then(|| ClaudeCodeSetupRequest {
            setup_token,
            model: args.model.as_deref().map(str::to_owned),
            effort: args.effort.as_deref().map(str::to_owned),
        }),
        environment_id: client.environment().map(str::to_owned),
    };

    let answer = match client.create_service(&project.id, &draft).await {
        Ok(answer) => answer,
        Err(error) => {
            return Err(match args.template.as_deref() {
                Some(key) => explain_template_refusal(error, key),
                None => error,
            })
        }
    };

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!(
        "  {} {} creado en {}{}",
        theme::CHECK.style(theme::success()),
        args.name.style(theme::strong()),
        project.name.style(theme::strong()),
        client
            .environment()
            .map_or_else(String::new, |environment| format!(" ({environment})")),
    );

    if let Some(installation) = &answer.body.github_app {
        println!(
            "  {} {}",
            theme::ARROW.style(theme::warning()),
            github::install_step(installation)
        );
    }

    if !args.connect_to.is_empty() {
        println!(
            "  {} conectado a {}",
            theme::ARROW.style(theme::muted()),
            args.connect_to.join(", "),
        );
    }

    println!(
        "  {} {}",
        theme::ARROW.style(theme::muted()),
        if args.upload {
            format!(
                "sin código todavía. Súbelo con `fundaia up {} {}` desde el directorio del proyecto",
                project.name, args.name
            )
        } else if args.no_deploy {
            format!(
                "sin desplegar. Despliégalo con `fundaia deploy {} {}` cuando quieras",
                project.name, args.name
            )
        } else {
            format!("desplegando. Míralo con `fundaia watch {}`", project.name)
        },
    );

    Ok(())
}

fn explain_template_refusal(error: anyhow::Error, key: &str) -> anyhow::Error {
    let Some(api) = error.downcast_ref::<ApiError>() else {
        return error;
    };

    if api.code == "not_found" {
        return error.context(format!(
            "el componente `{key}` no está disponible, porque no existe en esta \
             instancia o esta cuenta no puede añadirlo. `fundaia templates` lista \
             los que sí puede crear"
        ));
    }

    if api.code == "validation_failed" && api.message.contains("token") {
        return error.context(needs_setup_token(key));
    }

    error
}

fn needs_setup_token(key: &str) -> String {
    format!(
        "el componente `{key}` gasta tu propia suscripción de Claude, así que pásale el token \
         que imprime `claude setup-token` con --setup-token"
    )
}

async fn ask_setup_token(client: &ApiClient, key: &str, format: Format) -> Result<Option<String>> {
    let page = client.templates().await?;
    let Some(setup) = page
        .templates
        .iter()
        .find(|template| template.key == key)
        .and_then(|template| template.setup.as_ref())
    else {
        return Ok(None);
    };
    if setup.token_optional {
        return Ok(None);
    }

    let interactive = !format.is_json() && std::io::IsTerminal::is_terminal(&std::io::stdin());
    if !interactive {
        bail!(needs_setup_token(key));
    }

    eprintln!(
        "  El componente {} gasta tu propia suscripción de Claude.",
        key.style(theme::strong()),
    );
    eprintln!(
        "  {}",
        "Genera el token en tu ordenador con `claude setup-token` y pégalo aquí; no se ve al escribir."
            .style(theme::muted()),
    );
    eprint!("  Setup token: ");
    let token = rpassword::read_password().context("no se pudo leer el token del teclado")?;
    let token = token.trim().to_owned();
    if token.is_empty() {
        bail!("sin token no se puede crear el componente `{key}`. Pásalo con --setup-token o vuelve a intentarlo");
    }

    Ok(Some(token))
}

#[cfg(test)]
mod tests {
    use super::*;

    use reqwest::StatusCode;

    #[test]
    fn it_should_read_a_yaml_file_as_a_compose_file() {
        assert!(is_compose("docker-compose.yml", "{}"));
    }

    #[test]
    fn it_should_read_a_json_file_as_a_manifest() {
        assert!(!is_compose("tienda.fundaia.json", "services:"));
    }

    #[test]
    fn it_should_read_a_compose_file_of_another_name_by_its_content() {
        assert!(is_compose(
            "compose",
            "services:\n  web:\n    image: nginx\n"
        ));
    }

    #[test]
    fn it_should_read_a_manifest_of_another_name_by_its_content() {
        assert!(!is_compose("tienda", "  {\"manifest\": {}}"));
    }

    #[test]
    fn it_should_read_the_extension_whatever_its_case() {
        assert!(is_compose("COMPOSE.YAML", "{}"));
    }

    fn refusal(code: &str) -> anyhow::Error {
        ApiError {
            status: StatusCode::NOT_FOUND,
            code: code.to_owned(),
            message: "template 'claude-code' does not exist".to_owned(),
        }
        .into()
    }

    #[test]
    fn it_should_say_who_may_add_a_component_the_server_refused() {
        let explained = explain_template_refusal(refusal("not_found"), "claude-code");
        assert!(explained
            .to_string()
            .contains("esta cuenta no puede añadirlo"));
    }

    #[test]
    fn it_should_name_the_component_it_could_not_add() {
        let explained = explain_template_refusal(refusal("not_found"), "claude-code");
        assert!(explained.to_string().contains("claude-code"));
    }

    #[test]
    fn it_should_keep_the_server_answer_as_the_cause() {
        let explained = explain_template_refusal(refusal("not_found"), "claude-code");
        assert!(explained.downcast_ref::<ApiError>().is_some());
    }

    #[test]
    fn it_should_leave_a_failure_that_is_not_a_missing_component_alone() {
        let explained = explain_template_refusal(refusal("conflict"), "claude-code");
        assert!(!explained.to_string().contains("dueño"));
    }
}
