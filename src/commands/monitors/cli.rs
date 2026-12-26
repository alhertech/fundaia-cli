use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::commands::flags::either;
use crate::output::Format;

#[derive(Subcommand)]
pub enum MonitorCommand {
    /// The monitors of a project, with each one's state, what it checks, its
    /// uptime over 24 hours and 30 days, and its last answer.
    List { project: String },

    /// One monitor, with its last answer, its uptime over 24 hours, 7 and 30
    /// days and the response time of the last day.
    Show { project: String, monitor: String },

    /// Check a service's path, any public http(s) address with --endpoint, or
    /// wait for the pings of a cron job with --heartbeat.
    ///
    /// A heartbeat prints its secret ping address once, with snippets for
    /// crontab, the exit code and GitHub Actions.
    Add(MonitorAddArgs),

    /// Change what a monitor checks or how. Only what you pass changes.
    Edit(MonitorEditArgs),

    /// Give a heartbeat a new ping address and print it once. The old one
    /// answers 404 from then on, so once it has received pings this asks for
    /// the monitor's name with --confirm.
    Rotate {
        project: String,
        monitor: String,

        /// The monitor's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Delete a monitor and its history.
    Rm {
        project: String,
        monitor: String,

        /// The monitor's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Stop checking, keeping the history.
    Pause { project: String, monitor: String },

    /// Check again, from pending.
    Resume { project: String, monitor: String },
}

#[derive(Args)]
pub struct MonitorAddArgs {
    pub project: String,

    /// The service to check. Leave it out and pass --endpoint to check any
    /// address.
    pub service: Option<String>,

    /// Any public http:// or https:// address, instead of a service.
    #[arg(long, value_name = "URL", conflicts_with = "service")]
    pub endpoint: Option<String>,

    /// The path to ask the service for, e.g. /health. / by default.
    #[arg(long)]
    pub path: Option<String>,

    /// Straight to the container through the internal network, instead of its
    /// public address. For a service with no public address.
    #[arg(long)]
    pub internal: bool,

    /// How often, from 30s to 10m. 60s by default.
    #[arg(long, value_parser = super::parse_seconds)]
    pub every: Option<u32>,

    /// How long to wait for an answer, shorter than --every. 10s by default.
    #[arg(long, value_parser = super::parse_seconds)]
    pub timeout: Option<u32>,

    /// The status codes that count as up, such as 200, 2xx, 200-299 or 200,204.
    /// 2xx,3xx by default.
    #[arg(long)]
    pub expect: Option<String>,

    /// Text the answer must contain to count as up.
    #[arg(long)]
    pub keyword: Option<String>,

    /// Failures in a row before it is down and people are told. 3 by default.
    #[arg(long)]
    pub failures: Option<u32>,

    /// Wake a sleeping service to check it. By default it is skipped.
    #[arg(long)]
    pub wake: bool,

    /// What to call it. The service and path, or the host, by default.
    #[arg(long)]
    pub name: Option<String>,

    /// Wait for pings instead of checking, for a cron job, a backup or a
    /// worker. Say when with --every (1m to 30d), --cron or --task.
    #[arg(long, conflicts_with_all = ["service", "endpoint"])]
    pub heartbeat: bool,

    /// A five-field cron saying when the job runs, read in --zone.
    #[arg(long, conflicts_with = "every")]
    pub cron: Option<String>,

    /// The IANA zone --cron is read in. Europe/Madrid by default.
    #[arg(long, requires = "cron")]
    pub zone: Option<String>,

    /// How late a ping may be before it is down, and how long a started run may
    /// take, from 1m to 7d. 10m by default.
    #[arg(long, value_parser = super::parse_seconds)]
    pub grace: Option<u32>,

    /// The id of a scheduled task that pings it after every run; its cron is
    /// the schedule unless --every or --cron says otherwise.
    #[arg(long)]
    pub task: Option<String>,
}

#[derive(Args)]
pub struct MonitorEditArgs {
    pub project: String,

    /// Its name or id, as `monitors list` shows it.
    pub monitor: String,

    #[arg(long)]
    pub name: Option<String>,

    #[arg(long)]
    pub path: Option<String>,

    /// The new address of a URL monitor.
    #[arg(long, value_name = "URL")]
    pub endpoint: Option<String>,

    /// Check straight through the internal network from now on.
    #[arg(long, conflicts_with = "public")]
    pub internal: bool,

    /// Check through the public address from now on.
    #[arg(long)]
    pub public: bool,

    #[arg(long, value_parser = super::parse_seconds)]
    pub every: Option<u32>,

    #[arg(long, value_parser = super::parse_seconds)]
    pub timeout: Option<u32>,

    #[arg(long)]
    pub expect: Option<String>,

    #[arg(long, conflicts_with = "no_keyword")]
    pub keyword: Option<String>,

    /// Stop looking for a keyword.
    #[arg(long)]
    pub no_keyword: bool,

    #[arg(long)]
    pub failures: Option<u32>,

    /// Wake a sleeping service to check it.
    #[arg(long, conflicts_with = "no_wake")]
    pub wake: bool,

    /// Skip a sleeping service again.
    #[arg(long)]
    pub no_wake: bool,

    /// A heartbeat's new cron, read in --zone (or its current zone).
    #[arg(long, conflicts_with = "every")]
    pub cron: Option<String>,

    /// A heartbeat's zone for its cron.
    #[arg(long)]
    pub zone: Option<String>,

    /// A heartbeat's new grace, from 1m to 7d.
    #[arg(long, value_parser = super::parse_seconds)]
    pub grace: Option<u32>,
}

pub async fn run(client: &ApiClient, command: MonitorCommand, format: Format) -> Result<()> {
    match command {
        MonitorCommand::List { project } => super::list(client, &project, format).await,
        MonitorCommand::Show { project, monitor } => {
            super::show(client, &project, &monitor, format).await
        }
        MonitorCommand::Add(args) => {
            super::add(
                client,
                super::MonitorDraft {
                    project: &args.project,
                    service: args.service.as_deref(),
                    url: args.endpoint.as_deref(),
                    path: args.path.as_deref(),
                    internal: args.internal,
                    every: args.every,
                    timeout: args.timeout,
                    expect: args.expect.as_deref(),
                    keyword: args.keyword.as_deref(),
                    failures: args.failures,
                    wake: args.wake,
                    name: args.name.as_deref(),
                    heartbeat: args.heartbeat,
                    cron: args.cron.as_deref(),
                    zone: args.zone.as_deref(),
                    grace: args.grace,
                    task: args.task.as_deref(),
                },
                format,
            )
            .await
        }
        MonitorCommand::Edit(args) => {
            super::edit(
                client,
                &args.project,
                &args.monitor,
                super::MonitorChange {
                    name: args.name.as_deref(),
                    path: args.path.as_deref(),
                    url: args.endpoint.as_deref(),
                    via: if args.internal {
                        Some("internal")
                    } else if args.public {
                        Some("public")
                    } else {
                        None
                    },
                    every: args.every,
                    timeout: args.timeout,
                    expect: args.expect.as_deref(),
                    keyword: if args.no_keyword {
                        Some(None)
                    } else {
                        args.keyword.as_deref().map(Some)
                    },
                    failures: args.failures,
                    wake: either(args.wake, args.no_wake),
                    cron: args.cron.as_deref(),
                    zone: args.zone.as_deref(),
                    grace: args.grace,
                },
                format,
            )
            .await
        }
        MonitorCommand::Rotate {
            project,
            monitor,
            confirm,
        } => super::rotate(client, &project, &monitor, confirm.as_deref(), format).await,
        MonitorCommand::Rm {
            project,
            monitor,
            confirm,
        } => super::remove(client, &project, &monitor, confirm.as_deref(), format).await,
        MonitorCommand::Pause { project, monitor } => {
            super::switch(client, &project, &monitor, false, format).await
        }
        MonitorCommand::Resume { project, monitor } => {
            super::switch(client, &project, &monitor, true, format).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_read_how_often_a_monitor_checks() {
        let cli = Cli::try_parse_from([
            "fundaia", "monitors", "add", "tienda", "api", "--path", "/health", "--every", "5m",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Monitors {
                command: MonitorCommand::Add(MonitorAddArgs {
                    every: Some(300),
                    ..
                })
            }
        ));
    }

    #[test]
    fn it_should_read_a_heartbeat_every_five_minutes() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "monitors",
            "add",
            "tienda",
            "--heartbeat",
            "--every",
            "5m",
            "--grace",
            "2m",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Monitors {
                command: MonitorCommand::Add(MonitorAddArgs {
                    heartbeat: true,
                    every: Some(300),
                    grace: Some(120),
                    ..
                })
            }
        ));
    }

    #[test]
    fn it_should_read_a_heartbeat_cron_in_a_zone() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "monitors",
            "add",
            "tienda",
            "--heartbeat",
            "--cron",
            "0 3 * * *",
            "--zone",
            "Europe/Madrid",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Monitors { command: MonitorCommand::Add(MonitorAddArgs { zone: Some(zone), .. }) } if zone == "Europe/Madrid"
        ));
    }

    #[test]
    fn it_should_refuse_a_heartbeat_of_a_service() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "monitors",
            "add",
            "tienda",
            "api",
            "--heartbeat",
            "--every",
            "5m",
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_a_rotation_with_its_confirmation() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "monitors",
            "rotate",
            "tienda",
            "copia",
            "--confirm",
            "copia",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Monitors { command: MonitorCommand::Rotate { confirm: Some(name), .. } } if name == "copia"
        ));
    }

    #[test]
    fn it_should_refuse_a_monitor_of_a_service_and_a_url_at_once() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "monitors",
            "add",
            "tienda",
            "api",
            "--endpoint",
            "https://example.com",
        ])
        .is_err());
    }
}
