use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{ServiceCapabilities, SettingsPatch};
use crate::commands::flags::ProtectedFlag;
use crate::commands::replicas::autoscale_body;
use crate::commands::{analytics, dns, history, monitors};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme};

#[derive(Args)]
pub struct SettingsArgs {
    pub project: String,
    pub service: String,

    /// The repository this service builds from, as `owner/name`. For a
    /// service created from GitHub, the way to follow a repository that was
    /// renamed there; for one built from uploaded code, the way to build it
    /// from GitHub from then on. Read by the next deployment.
    #[arg(long)]
    pub repo: Option<String>,

    /// The branch to watch and build; `main` when an uploaded service
    /// moves to a repository without one. Read by the next deployment.
    #[arg(long)]
    pub branch: Option<String>,

    /// Memory ceiling, in MB.
    #[arg(long)]
    pub memory: Option<u32>,

    /// How many containers to run behind the one hostname (1 to 10). The
    /// gateway spreads requests over them; changing it redeploys the same
    /// image without cutting requests.
    #[arg(long)]
    pub replicas: Option<u32>,

    /// Put the replicas on other servers too, roomiest first. Only for a
    /// service that uses no other service of its environment.
    #[arg(long = "spread-replicas")]
    pub spread_replicas: Option<bool>,

    /// Which directory of the repository this service is, in a monorepo.
    #[arg(long)]
    pub root: Option<String>,

    /// What to run instead of the image's own entrypoint.
    #[arg(long = "start-command")]
    pub start_command: Option<String>,

    /// Deploy on tags instead of branch pushes. A glob such as `v*` deploys the
    /// newest matching tag, by version. An empty value follows the branch
    /// again.
    #[arg(long = "deploy-tags")]
    pub deploy_tags: Option<String>,

    /// Run once with the new image before it replaces the running one,
    /// e.g. `npx prisma migrate deploy`. A failure keeps the old version
    /// serving. An empty value clears it.
    #[arg(long = "pre-deploy")]
    pub pre_deploy: Option<String>,

    /// The path a deployment is considered live once it answers. Setting
    /// one is also how a service is moved onto HTTP checks.
    #[arg(long = "health-path")]
    pub health_path: Option<String>,

    /// What to ask (`auto`, `http`, `tcp`, or `none` for a worker that serves
    /// nothing). `tcp` is what a database brought in as a plain image needs,
    /// because asking it for HTTP burns the whole budget.
    #[arg(long = "health-probe")]
    pub health_probe: Option<String>,

    /// The whole wait, in seconds, before the deployment is called failed.
    #[arg(long = "health-timeout")]
    pub health_timeout_seconds: Option<u32>,

    /// How often it is asked again, in seconds.
    #[arg(long = "health-interval")]
    pub health_interval_seconds: Option<u32>,

    /// How long no answer is believed. A server can open its port before
    /// it has a database connection, and pass its check broken.
    #[arg(long = "health-grace")]
    pub health_grace_seconds: Option<u32>,

    /// Exactly this status. Unset accepts anything under 500, including a
    /// 404 on the health path itself.
    #[arg(long = "health-status")]
    pub health_expected_status: Option<u32>,

    /// `always`, `on-failure` or `no`.
    #[arg(long = "restart")]
    pub restart_policy: Option<String>,

    /// How many times the platform tries to bring it back after a crash,
    /// each attempt further apart than the last. Ten by default.
    #[arg(long = "restart-retries")]
    pub restart_max_retries: Option<u32>,

    /// Sleep when no traffic arrives, and wake on the next request.
    #[arg(long)]
    pub sleep: Option<bool>,

    /// How many minutes without a request before it sleeps. Eight hours
    /// (480) unless set; the next request pays the wake. Changing it does
    /// not restart the container.
    #[arg(long = "sleep-after")]
    pub sleep_after_minutes: Option<u32>,

    /// Deploy on its own when the branch moves.
    #[arg(long = "auto-deploy")]
    pub auto_deploy: Option<bool>,

    /// For a registry image or a catalogue component, deploy on its own when a
    /// newer image appears behind its tag (checked every six hours).
    #[arg(long = "auto-update")]
    pub image_auto_update: Option<bool>,

    /// Let the gateway hold this service's answers.
    #[arg(long = "cache")]
    pub cache_enabled: Option<bool>,

    /// How long a cached answer stays fresh, in seconds.
    #[arg(long = "cache-ttl")]
    pub cache_ttl_seconds: Option<u32>,

    /// When it must be on, in local time, such as `L-V 08:00-20:00`, `todos
    /// 09:00-18:00`, or several stretches as `"L-V 08:00-14:00 16:00-20:00; S
    /// 10:00-14:00"` (L M X J V S D). Outside them it sleeps once nothing is in
    /// flight, and a request still wakes it. `off` removes the hours.
    #[arg(long)]
    pub awake: Option<String>,

    /// The time zone of `--awake`, such as `Europe/Madrid`, the default.
    #[arg(long = "awake-tz")]
    pub awake_tz: Option<String>,

    /// Wake it as its hours begin, so the first visit does not wait. On
    /// unless set.
    #[arg(long = "awake-prewarm")]
    pub awake_prewarm: Option<bool>,

    /// Go back on its own to the previous healthy deployment when a new one
    /// crashes within ten minutes of going live. Once per deployment; a
    /// rollback never leads to another.
    #[arg(long = "auto-rollback")]
    pub auto_rollback: Option<bool>,

    /// Count visitors and page views at the gateway, with no script and no
    /// cookies (on or off). Off unless set; on starts counting and off stops
    /// it, both at once.
    #[arg(long, value_parser = analytics::switch_of)]
    pub analytics: Option<bool>,

    /// Let the platform choose how many replicas run, between two counts such
    /// as `1-5`. It adds replicas (two at most at a time) once the CPU or the
    /// requests stay above the target for a minute, and takes one away at a
    /// time after a quiet cooldown. Needs `--target-cpu`, `--target-rpm` or
    /// both. `off` leaves the count where it is.
    #[arg(long, value_name = "MIN-MAX")]
    pub autoscale: Option<String>,

    /// The CPU each replica should run at, in percent (10 to 95).
    #[arg(long = "target-cpu", requires = "autoscale", value_name = "PORCENTAJE")]
    pub target_cpu: Option<u32>,

    /// The requests per minute each replica should take.
    #[arg(long = "target-rpm", requires = "autoscale", value_name = "PETICIONES")]
    pub target_rpm: Option<u32>,

    /// How long the load must stay under 60 % of the target before a replica
    /// goes, such as `300` or `5m`. Five minutes unless set.
    #[arg(long, requires = "autoscale", value_parser = monitors::parse_seconds)]
    pub cooldown: Option<u32>,

    /// In a protected environment, its name typed back.
    #[arg(long, value_name = "ENTORNO")]
    pub confirm: Option<String>,
}

#[derive(Args)]
pub struct StopArgs {
    pub project: String,
    pub service: String,

    #[command(flatten)]
    pub protected: ProtectedFlag,
}

pub async fn settings(client: &ApiClient, args: SettingsArgs) -> Result<()> {
    let autoscale = args
        .autoscale
        .map(|range| autoscale_body(&range, args.target_cpu, args.target_rpm, args.cooldown))
        .transpose()
        .map_err(anyhow::Error::msg)?;
    let patch = SettingsPatch {
        repo_full_name: args.repo,
        branch: args.branch,
        memory_mb: args.memory,
        replicas: args.replicas,
        spread_replicas: args.spread_replicas,
        root_directory: args.root,
        start_command: args.start_command,
        pre_deploy_command: args.pre_deploy,
        deploy_tag_pattern: args.deploy_tags,
        health_path: args.health_path,
        health_probe: args.health_probe,
        health_timeout_seconds: args.health_timeout_seconds,
        health_interval_seconds: args.health_interval_seconds,
        health_grace_seconds: args.health_grace_seconds,
        health_expected_status: args.health_expected_status,
        restart_policy: args.restart_policy,
        restart_max_retries: args.restart_max_retries,
        sleep_enabled: args.sleep,
        sleep_after_minutes: args.sleep_after_minutes,
        auto_deploy: args.auto_deploy,
        image_auto_update: args.image_auto_update,
        cache_enabled: args.cache_enabled,
        cache_ttl_seconds: args.cache_ttl_seconds,
        awake_schedule: args.awake,
        awake_timezone: args.awake_tz,
        awake_prewarm: args.awake_prewarm,
        auto_rollback: args.auto_rollback,
        analytics: args.analytics,
        autoscale,
        confirm: args.confirm,
    };
    let (_, service) = client.locate(&args.project, &args.service).await?;

    client.update_settings(&service.id, &patch).await?;

    println!(
        "  {} Ajustes de {} guardados",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
    );
    println!(
        "  {}",
        "Los que cambian el contenedor lo reinician. Dormido, los recoge al despertar."
            .style(theme::muted()),
    );

    Ok(())
}

pub async fn services(client: &ApiClient, project_reference: &str, format: Format) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let page = client.services(&project.id).await?;

    if format.answered_in_json(&page) {
        return Ok(());
    }

    let mut table = Table::new(&["servicio", "estado", "origen", "host", "depende de"]);

    for service in &page.services {
        let dependencies: Vec<String> = page
            .edges
            .iter()
            .filter(|edge| edge.from == service.id)
            .filter_map(|edge| page.services.iter().find(|target| target.id == edge.to))
            .map(|target| target.name.clone())
            .collect();

        table.push(vec![
            Cell::styled(service.name.clone(), theme::strong()),
            Cell::styled(
                format!(
                    "{} {}",
                    theme::state_dot(&service.state),
                    theme::state_word(&service.state)
                ),
                theme::state_style(&service.state),
            ),
            Cell::styled(
                service
                    .repo_full_name
                    .clone()
                    .or_else(|| service.brand.clone())
                    .unwrap_or_default(),
                theme::muted(),
            ),
            Cell::styled(service.host.clone().unwrap_or_default(), theme::muted()),
            Cell::plain(if dependencies.is_empty() {
                String::new()
            } else {
                dependencies.join(", ")
            }),
        ]);
    }

    table.print_or(format_args!(
        "`{}` todavía no tiene servicios.",
        project.name
    ));
    Ok(())
}

pub async fn service(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let detail = client.service_detail(&found.id).await?;

    if format.answered_in_json(&detail) {
        return Ok(());
    }

    println!();
    println!(
        "  {} {} {}",
        theme::state_dot(&detail.environment.state),
        sanitise::plain(&detail.service.name).style(theme::strong()),
        theme::state_word(&detail.environment.state)
            .style(theme::state_style(&detail.environment.state)),
    );
    println!(
        "  {} {}",
        "id".style(theme::muted()),
        detail.environment.id.style(theme::muted())
    );
    if let Some(environment) = detail
        .project_environment
        .as_ref()
        .filter(|environment| !environment.is_default)
    {
        println!(
            "  {} {}",
            "entorno".style(theme::muted()),
            sanitise::plain(&environment.name)
        );
    }
    println!(
        "  {} {} MB, {} CPU, {}",
        "recursos".style(theme::muted()),
        detail.environment.memory_mb,
        detail.environment.cpus,
        if detail.environment.sleep_enabled {
            sleep_phrase(detail.environment.sleep_after_minutes)
        } else {
            "siempre despierto".to_owned()
        },
    );

    if let Some(description) = &detail.environment.awake_description {
        println!(
            "  {} {}",
            "horario".style(theme::muted()),
            sanitise::plain(description)
        );
    }

    if let Some(maintenance) = detail
        .environment
        .maintenance
        .as_ref()
        .filter(|state| state.enabled)
    {
        println!(
            "  {} {}",
            "acceso".style(theme::muted()),
            match &maintenance.message {
                Some(message) => format!(
                    "en mantenimiento, con el mensaje \"{}\"",
                    sanitise::plain(message)
                ),
                None => "en mantenimiento".to_owned(),
            }
            .style(theme::warning()),
        );
    }
    if let Some(protection) = detail
        .environment
        .protection
        .as_ref()
        .filter(|state| state.enabled)
    {
        println!(
            "  {} protegido con contraseña ({})",
            "acceso".style(theme::muted()),
            sanitise::plain(protection.username.as_deref().unwrap_or("sin usuario")),
        );
    }
    if let Some(allowlist) = detail
        .environment
        .ip_allowlist
        .as_ref()
        .filter(|state| state.enabled)
    {
        println!(
            "  {} solo desde {}",
            "acceso".style(theme::muted()),
            sanitise::plain(&allowlist.entries.join(", ")),
        );
    }
    if let Some(per_minute) = detail
        .environment
        .rate_limit
        .as_ref()
        .filter(|state| state.enabled)
        .and_then(|state| state.per_minute)
    {
        println!(
            "  {} {per_minute} peticiones por minuto y dirección",
            "límite".style(theme::muted()),
        );
    }

    if let Some(glance) = detail.capabilities.as_ref().and_then(capability_glance) {
        println!("  {} {glance}", "ofrece".style(theme::muted()));
    }

    println!(
        "  {} {}{}",
        "salud".style(theme::muted()),
        match &detail.environment.health_path {
            Some(path) => sanitise::plain(path),
            None => match detail.environment.health_probe_resolved.as_deref() {
                Some("tcp") => "el puerto acepta conexiones".to_owned(),
                Some("none") => "solo que siga en pie".to_owned(),
                _ => "/".to_owned(),
            },
        },
        match (
            detail.environment.health_path.as_deref(),
            detail.environment.health_path_origin.as_deref(),
        ) {
            (Some(_), Some("detected")) => " (detectada)".style(theme::muted()).to_string(),
            _ => String::new(),
        },
    );

    for domain in detail.domains.iter().filter(|domain| domain.enabled) {
        println!(
            "  {} {}",
            "host".style(theme::muted()),
            sanitise::plain(&domain.url).style(theme::accent())
        );
    }

    if let Some(deployment) = detail
        .live_deployment
        .as_ref()
        .or(detail.active_deployment.as_ref())
    {
        println!(
            "  {} #{} {}",
            "desplegado".style(theme::muted()),
            deployment.number,
            history::what_shipped(deployment).style(theme::muted()),
        );
    }

    println!();
    Ok(())
}

fn capability_glance(capabilities: &ServiceCapabilities) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if let Some(framework) = &capabilities.framework {
        parts.push(match &capabilities.framework_version {
            Some(version) => format!("{framework} {version}"),
            None => framework.clone(),
        });
    }
    if let Some(port) = capabilities.declared_port {
        parts.push(format!(":{port}"));
    }
    for endpoint in capabilities.endpoints.iter().take(3) {
        parts.push(endpoint.path.clone());
    }

    (!parts.is_empty()).then(|| sanitise::plain(&parts.join(", ")))
}

pub async fn capabilities(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let detail = client.service_detail(&found.id).await?;

    let Some(capabilities) = detail.capabilities else {
        if format.answered_in_json(&serde_json::Value::Null) {
            return Ok(());
        }
        println!("\n  Todavía no se ha leído este repositorio.\n");
        return Ok(());
    };

    if format.answered_in_json(&capabilities) {
        return Ok(());
    }

    println!();
    if let Some(framework) = &capabilities.framework {
        println!(
            "  {} {}{}",
            "framework".style(theme::muted()),
            sanitise::plain(framework),
            match &capabilities.framework_version {
                Some(version) => format!(" {}", sanitise::plain(version)),
                None => String::new(),
            },
        );
    }
    if let Some(port) = capabilities.declared_port {
        println!("  {} {port}", "puerto".style(theme::muted()));
    }

    for endpoint in &capabilities.endpoints {
        println!(
            "  {}  {}  {}",
            sanitise::plain(&endpoint.path).style(theme::accent()),
            sanitise::plain(&endpoint.kind).style(theme::muted()),
            sanitise::plain(&endpoint.evidence).style(theme::muted()),
        );
    }

    if capabilities.shallow {
        println!(
            "\n  {}",
            "leído sin descargar el repositorio; el próximo despliegue mirará dentro del código"
                .style(theme::muted())
        );
    }
    println!();
    Ok(())
}

fn sleep_phrase(sleep_after_minutes: u32) -> String {
    match sleep_after_minutes {
        0 => "duerme sin tráfico".to_owned(),
        minutes if minutes % 60 == 0 => format!("duerme tras {} h sin tráfico", minutes / 60),
        minutes => format!("duerme tras {minutes} min sin tráfico"),
    }
}

pub async fn stop(client: &ApiClient, args: &StopArgs) -> Result<()> {
    let client = &args.protected.applied_to(client);
    let (_, service) = client.locate(&args.project, &args.service).await?;

    client.stop(&service.id).await?;
    println!(
        "  {} {} parado, y despertará con la siguiente petición",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
    );

    Ok(())
}

pub async fn encryption(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    enabled: bool,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    println!(
        "  {}",
        if enabled {
            "Cifrando… se reescribe lo que ya está guardado.".style(theme::muted())
        } else {
            "Quitando el cifrado por defecto…".style(theme::muted())
        }
    );

    let outcome = client.set_encryption(&service.id, enabled).await?;

    if !outcome.enabled {
        println!(
            "  {} Cifrado desactivado para lo nuevo en {} bucket(s)",
            theme::CHECK.style(theme::success()),
            outcome.buckets.len(),
        );
        return Ok(());
    }

    println!(
        "  {} Cifrado activado en {} bucket(s), {} objeto(s) reescrito(s)",
        theme::CHECK.style(theme::success()),
        outcome.buckets.len(),
        outcome.re_encrypted,
    );
    println!(
        "  {}",
        "La clave vive en el llavero de la plataforma. Si se pierde, los objetos no se recuperan."
            .style(theme::muted()),
    );

    Ok(())
}

pub async fn expose(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    public: bool,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    let outcome = client.set_public_access(&service.id, public).await?;

    if !public {
        println!(
            "  {} {} sale de internet",
            theme::CHECK.style(theme::success()),
            service.name.style(theme::strong()),
        );
        println!(
            "  {}",
            "Sus dominios quedan apagados y sus registros DNS borrados. Los demás servicios del \
             proyecto lo siguen alcanzando por su nombre."
                .style(theme::muted()),
        );
        return Ok(());
    }

    println!(
        "  {} {} es público",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
    );

    let serving: Vec<_> = outcome
        .domains
        .iter()
        .filter(|domain| domain.enabled)
        .collect();

    if serving.is_empty() {
        println!(
            "  {}",
            "Todavía sin dominio. Dale uno con `fundaia domains add`.".style(theme::muted()),
        );
    } else {
        for domain in serving {
            println!("    https://{}", domain.host);
        }
    }

    Ok(())
}

pub async fn delete(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    if confirmation != Some(service.name.as_str()) {
        return Err(Refused::invalid(format!(
            "escribe `--confirm {}` para eliminarlo, y con él se van sus despliegues, dominios y variables",
            service.name
        ))
        .into());
    }

    let deletion = client.delete_service(&service.service_id).await?;

    if format.answered_in_json(
        &serde_json::json!({ "deleted": service.service_id, "dns": deletion.dns }),
    ) {
        return Ok(());
    }

    println!(
        "  {} {} eliminado",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::strong()),
    );
    dns::print_cleanup(&deletion.dns);

    Ok(())
}

pub async fn rename_service(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    name: &str,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;

    client.rename_service(&service.service_id, name).await?;

    println!(
        "  {} {} {} {}",
        theme::CHECK.style(theme::success()),
        service.name.style(theme::muted()),
        theme::ARROW,
        name.style(theme::strong()),
    );
    println!(
        "  {} variables y direcciones internas reescritas; el dominio cambia en el siguiente despliegue",
        theme::ARROW.style(theme::muted()),
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_read_analytics_off_in_the_settings() {
        let cli =
            Cli::try_parse_from(["fundaia", "settings", "tienda", "web", "--analytics", "off"])
                .unwrap();
        assert!(matches!(
            cli.command,
            Command::Settings(SettingsArgs {
                analytics: Some(false),
                ..
            })
        ));
    }

    #[test]
    fn it_should_take_an_autoscaling_range_with_its_targets() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "settings",
            "tienda",
            "web",
            "--autoscale",
            "1-5",
            "--target-cpu",
            "70",
            "--target-rpm",
            "600",
            "--cooldown",
            "5m",
        ])
        .is_ok());
    }

    #[test]
    fn it_should_refuse_an_autoscaling_target_without_a_range() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "settings",
            "tienda",
            "web",
            "--target-cpu",
            "70"
        ])
        .is_err());
    }

    #[test]
    fn it_should_strip_the_escapes_out_of_what_a_repository_offers() {
        let offered = ServiceCapabilities {
            framework: Some("next\u{1b}[2J".to_owned()),
            framework_version: Some("15".to_owned()),
            rendering: String::new(),
            declared_port: Some(3000),
            endpoints: vec![crate::api::models::CapabilityEndpoint {
                path: "/api\u{1b}]52;c;ZXZpbA==\u{7}/users".to_owned(),
                kind: "rest".to_owned(),
                evidence: "src/a.ts".to_owned(),
                confidence: String::new(),
            }],
            shallow: false,
        };

        assert_eq!(
            capability_glance(&offered).as_deref(),
            Some("next 15, :3000, /api/users")
        );
    }

    #[test]
    fn it_should_say_the_idle_window_in_hours_when_it_is_whole_hours() {
        assert_eq!(sleep_phrase(480), "duerme tras 8 h sin tráfico");
    }

    #[test]
    fn it_should_say_the_idle_window_in_minutes_otherwise() {
        assert_eq!(sleep_phrase(90), "duerme tras 90 min sin tráfico");
    }

    #[test]
    fn it_should_not_invent_a_window_a_server_did_not_send() {
        assert_eq!(sleep_phrase(0), "duerme sin tráfico");
    }
}
