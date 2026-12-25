use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::{ApiClient, DrainDraft};
use crate::commands::flags::either;
use crate::output::Format;

#[derive(Subcommand)]
pub enum DrainsCommand {
    /// Ship a project's logs to a destination.
    ///
    /// `--kind betterstack --secret <source token>`, `--kind axiom --dataset
    /// <name> --secret <token>`, `--kind datadog --site datadoghq.eu --secret
    /// <API key>`, `--kind loki --endpoint <push URL> [--user <id> --secret
    /// <password>]`, `--kind otlp --endpoint <URL> [--header 'K: V']` or
    /// `--kind http --endpoint <URL> [--header 'K: V']`. The secret is sealed
    /// and never shown again.
    Add(DrainAddArgs),

    /// Rename it, narrow what it carries, pause or resume it, or replace its
    /// destination or secret.
    Set(DrainSetArgs),

    /// Send one test line now and say what the destination answered.
    Test { project: String, drain: String },

    /// Stop shipping to it and forget its destination and secret.
    Rm { project: String, drain: String },
}

#[derive(Args)]
pub struct DrainTargetArgs {
    /// What to call it; the destination's name when omitted.
    #[arg(long)]
    pub name: Option<String>,

    /// For http, loki and otlp, the public https:// address that receives the
    /// lines (its /loki/api/v1/push for Loki, its /v1/logs for OTLP).
    #[arg(long)]
    pub endpoint: Option<String>,

    /// The destination's credential, which is Better Stack's source token, an
    /// Axiom token, a Datadog API key or Loki's password.
    #[arg(long)]
    pub secret: Option<String>,

    /// For betterstack, the ingesting host, when it is not
    /// in.logs.betterstack.com.
    #[arg(long)]
    pub host: Option<String>,

    /// For axiom, the dataset to ingest into.
    #[arg(long)]
    pub dataset: Option<String>,

    /// For datadog, the site of the account, datadoghq.com unless said.
    #[arg(long)]
    pub site: Option<String>,

    /// For loki, the X-Scope-OrgID tenant.
    #[arg(long)]
    pub tenant: Option<String>,

    /// For loki, the basic-auth user (the instance id on Grafana Cloud).
    #[arg(long)]
    pub user: Option<String>,

    /// For http and otlp, an extra header written as `Name: value`; repeat it
    /// for several. Values are sealed; only the names are shown.
    #[arg(long = "header", value_parser = super::header_of)]
    pub headers: Vec<(String, String)>,

    /// For http, ndjson (one object per line, the default) or json (an array).
    #[arg(long = "body", value_parser = ["ndjson", "json"])]
    pub body_format: Option<String>,

    /// Only these services, comma-separated.
    #[arg(long, value_delimiter = ',')]
    pub services: Option<Vec<String>>,

    /// Only these environments, comma-separated.
    #[arg(long = "envs", value_delimiter = ',')]
    pub environments: Option<Vec<String>>,
}

#[derive(Args)]
pub struct DrainAddArgs {
    pub project: String,

    /// http, betterstack, axiom, datadog, loki or otlp.
    #[arg(long, value_parser = super::KINDS)]
    pub kind: String,

    #[command(flatten)]
    pub target: DrainTargetArgs,

    /// Ship build and deploy logs too, not only what the containers print.
    #[arg(long)]
    pub build: bool,
}

#[derive(Args)]
pub struct DrainSetArgs {
    pub project: String,

    /// Its name or id, as `drains` shows it.
    pub drain: String,

    #[command(flatten)]
    pub target: DrainTargetArgs,

    /// Ship build and deploy logs too (true) or stop (false).
    #[arg(long)]
    pub build: Option<bool>,

    /// Stop shipping without forgetting it.
    #[arg(long, conflicts_with = "resume")]
    pub pause: bool,

    /// Start shipping again; a failing drain is tried at once.
    #[arg(long)]
    pub resume: bool,
}

pub async fn run(
    client: &ApiClient,
    project: Option<String>,
    command: Option<DrainsCommand>,
    format: Format,
) -> Result<()> {
    match (command, project) {
        (Some(DrainsCommand::Add(args)), _) => {
            let headers = args.target.headers.clone();
            super::add(
                client,
                &args.project,
                drain_draft(
                    &args.target,
                    &headers,
                    Some(&args.kind),
                    Some(args.build),
                    None,
                ),
                format,
            )
            .await
        }
        (Some(DrainsCommand::Set(args)), _) => {
            let headers = args.target.headers.clone();
            let enabled = either(args.resume, args.pause);
            super::set(
                client,
                &args.project,
                &args.drain,
                drain_draft(&args.target, &headers, None, args.build, enabled),
                format,
            )
            .await
        }
        (Some(DrainsCommand::Test { project, drain }), _) => {
            super::test(client, &project, &drain, format).await
        }
        (Some(DrainsCommand::Rm { project, drain }), _) => {
            super::remove(client, &project, &drain, format).await
        }
        (None, Some(project)) => super::list(client, &project, format).await,
        (None, None) => unreachable!("clap requires the project when there is no subcommand"),
    }
}

pub fn drain_draft<'a>(
    target: &'a DrainTargetArgs,
    headers: &'a [(String, String)],
    kind: Option<&'a str>,
    include_build: Option<bool>,
    enabled: Option<bool>,
) -> DrainDraft<'a> {
    DrainDraft {
        kind,
        name: target.name.as_deref(),
        url: target.endpoint.as_deref(),
        secret: target.secret.as_deref(),
        host: target.host.as_deref(),
        dataset: target.dataset.as_deref(),
        site: target.site.as_deref(),
        tenant: target.tenant.as_deref(),
        username: target.user.as_deref(),
        format: target.body_format.as_deref(),
        headers,
        services: target.services.as_deref(),
        environments: target.environments.as_deref(),
        include_build,
        enabled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_read_drains_with_a_project_as_the_list() {
        let cli = Cli::try_parse_from(["fundaia", "drains", "tienda"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Drains {
                project: Some(_),
                command: None
            }
        ));
    }

    #[test]
    fn it_should_read_drains_add_as_a_new_drain() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "drains",
            "add",
            "tienda",
            "--kind",
            "betterstack",
            "--secret",
            "tok",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Drains {
                command: Some(DrainsCommand::Add(_)),
                ..
            }
        ));
    }

    #[test]
    fn it_should_refuse_a_drain_kind_it_does_not_know() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "drains",
            "add",
            "tienda",
            "--kind",
            "papertrail"
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_a_repeated_header() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "drains",
            "add",
            "tienda",
            "--kind",
            "http",
            "--header",
            "Authorization: Bearer x",
            "--header",
            "X-Equipo: web",
        ])
        .unwrap();
        let Command::Drains {
            command: Some(DrainsCommand::Add(args)),
            ..
        } = cli.command
        else {
            panic!("not a drain")
        };
        assert_eq!(args.target.headers.len(), 2);
    }
}
