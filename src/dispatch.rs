use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result};

use crate::api::client::ApiClient;
use crate::api::foresight::Foresight;
use crate::cli::{built, Cli, Command};
use crate::commands::{
    access, account, agent, alerts, analytics, approvals, assistant, backups, board, bulk, canvas,
    catalogue, changelog, chat, connections, console, consumption, costs, creation, data, database,
    deploy, dns, domains, drains, edge, email, environments, files, forum, github, guide, history,
    hooks, incidents, insights, invoicing, legal_notices, local, login, logs, monitors, plans,
    previews, profiles, projects, recipe, release, repair, replicas, requests, rules, schema,
    servers, service_config, services, sessions, shared, site, skill, status, tasks, upload,
    variables, visibility, volumes, watch, webhooks, workflows, workspace,
};
use crate::config::Config;
use crate::output::Format;
use crate::{config, exit, update};

pub fn run_offline(command: &Command, format: Format) -> Result<()> {
    match command {
        Command::Completions { shell } => {
            clap_complete::generate(*shell, &mut built(), "fundaia", &mut std::io::stdout());
            Ok(())
        }
        Command::Schema(schema::cli::SchemaArgs { command, brief }) => {
            schema::run(&built(), command, *brief, format)
        }
        Command::Guide => guide::run(format),
        Command::Skill { command } => match command {
            None | Some(skill::SkillCommand::Show) => skill::show(&built(), format),
            Some(skill::SkillCommand::Install { project }) => {
                skill::install(&built(), *project, format)
            }
            Some(skill::SkillCommand::Path { project }) => skill::print_path(*project, format),
        },
        _ => unreachable!("only the commands that reach nothing are answered offline"),
    }
}

pub async fn run(cli: Cli, format: Format, foresight: Arc<Foresight>) -> Result<()> {
    match &cli.command {
        Command::Login(login::LoginArgs {
            url,
            as_profile,
            no_browser,
        }) => return login::run(url, as_profile, !no_browser).await,
        Command::Logout(login::LogoutArgs { profile }) => return login::logout(profile.as_deref()),
        Command::Profiles => return profiles::list(format),
        Command::Use(profiles::UseArgs { profile }) => return profiles::select(profile, format),
        Command::Upgrade { check } => {
            return update::upgrade(env!("CARGO_PKG_VERSION"), *check).await
        }
        Command::Changelog(args) => {
            return if args.history {
                changelog::show_history(format)
            } else if args.platform {
                changelog::show_platform(&connect_publicly(&cli)?, args, format).await
            } else {
                changelog::show(args, format)
            };
        }
        Command::Completions { .. }
        | Command::Schema(_)
        | Command::Guide
        | Command::Skill { .. } => return run_offline(&cli.command, format),
        Command::Plans(args) if args.lists_the_catalogue() => {
            return plans::catalogue(&connect_publicly(&cli)?, format).await
        }
        _ => {}
    }

    let client = connect(&cli)?
        .with_environment(cli.environment.as_deref())
        .foreseeing(foresight, memory_file());

    match cli.command {
        Command::Login(_)
        | Command::Logout(_)
        | Command::Profiles
        | Command::Use(_)
        | Command::Upgrade { .. }
        | Command::Changelog(_)
        | Command::Completions { .. }
        | Command::Schema(_)
        | Command::Guide
        | Command::Skill { .. } => {
            unreachable!("handled above")
        }

        Command::Whoami => login::whoami(&client, format).await,
        Command::Status => projects::status(&client, format).await,
        Command::Projects => projects::projects(&client, format).await,
        Command::Project { command } => projects::run(&client, command, format).await,
        Command::Envs { project } => environments::list(&client, &project, format).await,
        Command::Webhooks { project } => webhooks::list(&client, &project, format).await,
        Command::Webhook { command } => webhooks::run(&client, command, format).await,
        Command::Drains { project, command } => {
            drains::cli::run(&client, project, command, format).await
        }
        Command::Analytics(args) => analytics::run(&client, &args, format).await,
        Command::Site { command } => site::run(&client, command, format).await,
        Command::Servers { command } => servers::cli::run(&client, command, format).await,
        Command::Env { command } => environments::cli::run(&client, command, format).await,
        Command::Services { project } => services::services(&client, &project, format).await,
        Command::Service { project, service } => {
            services::service(&client, &project, &service, format).await
        }
        Command::Canvas { command } => canvas::run(&client, command, format).await,
        Command::Templates { command } => catalogue::templates(&client, command, format).await,
        Command::DeployLink(args) => catalogue::deploy_link(&client, &args, format).await,
        Command::New(args) => creation::create_service(&client, &args, format).await,
        Command::Agent(args) => agent::agent(&client, args, format).await,
        Command::Rename {
            project,
            service,
            name,
        } => services::rename_service(&client, &project, &service, &name).await,
        Command::Up(args) => upload::run(&client, &args, format).await,
        Command::Uploads { project, service } => {
            upload::list(&client, &project, &service, format).await
        }
        Command::Deploy(args) => deploy::run(&client, &args, format).await,
        Command::Redeploy(args) => deploy::redeploy(&client, &args, format).await,
        Command::Rollback(args) => deploy::rollback(&client, &args, format).await,
        Command::Cancel {
            project,
            service,
            deployment,
        } => deploy::cancel(&client, &project, &service, deployment, format).await,
        Command::Stop(args) => services::stop(&client, &args).await,
        Command::Bulk(args) => bulk::run(&client, &args, format).await,
        Command::Hooks { command } => hooks::run(&client, command, format).await,
        Command::History {
            project,
            service,
            limit,
            commit,
        } => {
            history::history(
                &client,
                &project,
                &service,
                limit,
                commit.as_deref(),
                format,
            )
            .await
        }
        Command::Commit(args) => history::commit(&client, args, format).await,
        Command::Watch { project, service } => {
            watch::run(&client, project.as_deref(), service.as_deref(), format).await
        }
        Command::Logs(args) => logs::run(&client, &args, format).await,
        Command::Incidents {
            project,
            service,
            decided,
            limit,
        } => {
            incidents::incidents(
                &client,
                &project,
                service.as_deref(),
                decided,
                limit,
                format,
            )
            .await
        }
        Command::Workflows { command } => workflows::cli::run(&client, command, format).await,
        Command::Approvals { project, service } => {
            approvals::approvals(&client, &project, service.as_deref(), format).await
        }
        Command::Approve { id } => approvals::approve_deployment(&client, &id, format).await,
        Command::Reject { id } => approvals::reject_deployment(&client, &id, format).await,
        Command::Autofix(args) => incidents::autofix(&client, args, format).await,
        Command::Fix { id, command } => repair::fix(&client, id, command, format).await,
        Command::Attention => insights::attention(&client, format).await,
        Command::Health { project } => insights::health(&client, &project, format).await,
        Command::Diagnose(args) => insights::diagnose(&client, &args, format).await,
        Command::Grep(args) => insights::grep(&client, &args, format).await,
        Command::Deps { project, service } => {
            insights::dependencies(&client, &project, &service, format).await
        }
        Command::Import(args) => creation::import(&client, &args, format).await,
        Command::Stack { command } => creation::cli::stack(&client, command, format).await,
        Command::Duplicate {
            project,
            service,
            name,
            no_deploy,
        } => creation::duplicate(&client, &project, &service, &name, !no_deploy, format).await,
        Command::Export { project, file } => {
            insights::export(&client, &project, file.as_deref(), format).await
        }
        Command::Compare {
            project,
            service,
            from,
            to,
        } => insights::compare(&client, &project, &service, from, to, format).await,
        Command::Probe {
            project,
            service,
            path,
        } => insights::probe(&client, &project, &service, &path, format).await,
        Command::Wake { project, service } => {
            insights::wake(&client, &project, &service, format).await
        }
        Command::Replicas { project, service } => {
            replicas::list(&client, &project, &service, format).await
        }
        Command::Security { command } => repair::security(&client, command, format).await,
        Command::Issue { kind, id } => repair::issue(&client, &kind, &id, format).await,
        Command::Incident { id, status } => {
            incidents::decide_incident(&client, &id, &status, format).await
        }
        Command::SignIns { limit } => sessions::sign_ins(&client, limit, format).await,
        Command::Account { command } => account::run(&client, command, format).await,
        Command::Github { command } => github::run(&client, command, format).await,
        Command::Sessions { command } => sessions::run(&client, command, format).await,
        Command::Activity { project, limit } => {
            history::activity(&client, &project, limit, format).await
        }
        Command::Metrics {
            project,
            service,
            minutes,
        } => consumption::metrics(&client, &project, &service, minutes, format).await,
        Command::Consumption {
            project,
            service,
            range,
        } => consumption::consumption(&client, &project, &service, &range, format).await,
        Command::AgentActivity {
            project,
            service,
            range,
            outcome,
        } => {
            consumption::agent_activity(
                &client,
                &project,
                &service,
                &range,
                outcome.as_deref(),
                format,
            )
            .await
        }
        Command::Data { command } => data::cli::run(&client, command, format).await,
        Command::Shared { command } => shared::run(&client, command, format).await,
        Command::Variables { command } => variables::run(&client, command, format).await,
        Command::Access { command } => access::run(&client, command, format).await,
        Command::Backups { command } => backups::run(&client, command, format).await,
        Command::Database { command } => database::cli::run(&client, command, format).await,
        Command::Domains { command } => domains::run(&client, command, format).await,
        Command::Dns { command } => dns::cli::run(&client, command, format).await,
        Command::Connect {
            project,
            service,
            provider,
        } => connections::connect(&client, &project, &service, &provider).await,
        Command::Disconnect {
            project,
            service,
            provider,
        } => connections::disconnect(&client, &project, &service, &provider).await,
        Command::Connectable { project, service } => {
            connections::candidates(&client, &project, &service, format).await
        }
        Command::Volumes { command } => volumes::run(&client, command, format).await,
        Command::Recipe { command } => recipe::run(&client, command, format).await,
        Command::Config { command } => service_config::run(&client, command, format).await,
        Command::Capabilities { project, service } => {
            services::capabilities(&client, &project, &service, format).await
        }
        Command::Capacity => consumption::capacity(&client, format).await,
        Command::Settings(args) => services::settings(&client, args).await,
        Command::Expose {
            project,
            service,
            off,
        } => services::expose(&client, &project, &service, !off).await,
        Command::Deployments {
            active,
            failed,
            limit,
        } => visibility::deployments(&client, active, failed, limit, format).await,
        Command::StatusPage(args) => status::cli::project(&client, args, format).await,
        Command::Costs(args) => costs::costs(&client, &args, format).await,
        Command::Plans(args) => plans::run(&client, args, format).await,
        Command::Billing(args) => invoicing::run(&client, args, format).await,
        Command::LegalNotices(args) => legal_notices::run(&client, args, format).await,
        Command::Budget(args) => costs::budget(&client, &args, format).await,
        Command::Savings(args) => costs::savings(&client, &args, format).await,
        Command::Digest { command } => costs::cli::digest(&client, command, format).await,
        Command::PlatformStatus { command } => {
            status::cli::platform(&client, command, format).await
        }
        Command::Previews { project, switch } => {
            previews::run(
                &client,
                &project,
                switch.as_deref().map(|word| word == "on"),
                format,
            )
            .await
        }
        Command::Pull { project, service } => {
            console::pull(&client, &project, &service, format).await
        }
        Command::Tasks { command } => tasks::cli::run(&client, command, format).await,
        Command::Files { command } => files::run(&client, command, format).await,
        Command::Exec {
            project,
            service,
            command,
        } => console::exec(&client, &project, &service, &command, format).await,
        Command::Run {
            project,
            service,
            print,
            command,
        } => local::run(&client, &project, &service, &command, print, format).await,
        Command::Shell { project, service } => {
            local::shell(&client, &project, &service, format).await
        }
        Command::Maintenance {
            project,
            service,
            off,
            message,
        } => {
            edge::maintenance(
                &client,
                &project,
                &service,
                !off,
                message.as_deref(),
                format,
            )
            .await
        }
        Command::Protect {
            project,
            service,
            user,
            password,
        } => {
            edge::protect(
                &client,
                &project,
                &service,
                &user,
                password.as_deref(),
                format,
            )
            .await
        }
        Command::Unprotect { project, service } => {
            edge::unprotect(&client, &project, &service, format).await
        }
        Command::Requests(args) => requests::run(&client, &args, format).await,
        Command::Allow(args) => edge::allow(&client, &args, format).await,
        Command::Ratelimit {
            project,
            service,
            rate,
        } => edge::rate_limit(&client, &project, &service, &rate, format).await,
        Command::Encrypt {
            project,
            service,
            off,
        } => services::encryption(&client, &project, &service, !off).await,
        Command::Delete {
            project,
            service,
            confirm,
        } => services::delete(&client, &project, &service, confirm.as_deref(), format).await,
        Command::Workspace { command } => workspace::cli::run(&client, command, format).await,
        Command::Forum(args) => forum::cli::run(&client, args, format).await,
        Command::Chat(args) => chat::cli::run(&client, args, format).await,
        Command::Board(args) => board::cli::run(&client, args, format).await,
        Command::Email(args) => email::run(&client, args, format).await,
        Command::Monitors { command } => monitors::cli::run(&client, command, format).await,
        Command::Alerts { command } => alerts::cli::run(&client, command, format).await,
        Command::Rules(args) => rules::show(&client, &args, format).await,
        Command::Redirects { command } => rules::cli::redirects(&client, command, format).await,
        Command::Headers { command } => rules::cli::headers(&client, command, format).await,
        Command::Cors(args) => rules::cors(&client, &args, format).await,
        Command::Routes { command } => rules::cli::routes(&client, command, format).await,
        Command::ErrorPage(args) => rules::error_page(&client, &args, format).await,
        Command::Freeze { command } => release::cli::freeze(&client, command, format).await,
        Command::Schedule { command } => release::cli::schedule(&client, command, format).await,
        Command::Ask(args) => assistant::answer(&client, &args, format).await,
        Command::Search(args) => assistant::search(&client, &args, format).await,
    }
}

fn connect_publicly(cli: &Cli) -> Result<ApiClient> {
    match &cli.url {
        Some(url) => ApiClient::new(url, cli.token.clone()),
        None => connect(cli),
    }
}

fn memory_file() -> Option<PathBuf> {
    config::config_path()
        .ok()
        .map(|file| file.with_file_name("foresight.json"))
}

fn connect(cli: &Cli) -> Result<ApiClient> {
    if let (Some(url), Some(token)) = (&cli.url, &cli.token) {
        return ApiClient::new(url, Some(token.clone()));
    }

    let config = Config::load().context("could not read the configuration")?;
    let (name, profile) = config.profile(cli.profile.as_deref())?;
    let url = cli.url.as_deref().unwrap_or(&profile.url);

    if cli.token.is_none() && !config::same_host(url, &profile.url) {
        return Err(exit::Refused::invalid(format!(
            "--url points at {} but the profile \"{name}\" was saved for {}, so pass --token (or FUNDAIA_TOKEN) as well, or log in to that instance as its own profile",
            config::host_of(url),
            config::host_of(&profile.url)
        ))
        .into());
    }

    ApiClient::new(
        url,
        Some(cli.token.clone().unwrap_or_else(|| profile.token.clone())),
    )
}
