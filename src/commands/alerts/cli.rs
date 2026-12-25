use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::exit;
use crate::output::Format;

#[derive(Subcommand)]
pub enum AlertCommand {
    /// The alerts of a project, with each one's service, its rule in words,
    /// whether it is firing and when it last did.
    List { project: String },

    /// Watch a service with --logs, --error-rate or --latency.
    Add(AlertAddArgs),

    /// Change an alert. Changing what it measures calms it, without telling
    /// anyone, so it is judged again from scratch.
    Edit(AlertEditArgs),

    /// Delete an alert. Its past firings stay in the history.
    Rm {
        project: String,
        alert: String,

        /// The alert's own name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Stop watching, keeping the rule.
    Pause { project: String, alert: String },

    /// Watch again.
    Resume { project: String, alert: String },
}

#[derive(Args)]
#[command(group(clap::ArgGroup::new("measure").required(true).args(["logs", "error_rate", "latency"])))]
pub struct AlertAddArgs {
    pub project: String,
    pub service: String,

    /// Fire when this text appears in what the service prints (case does not
    /// matter), --count times within --minutes.
    #[arg(long)]
    pub logs: Option<String>,

    /// Fire when more than this percentage of the gateway's answers of the last
    /// five minutes are 5xx.
    #[arg(long)]
    pub error_rate: Option<f64>,

    /// Fire when the p95 of the last five minutes passes this many
    /// milliseconds.
    #[arg(long)]
    pub latency: Option<u32>,

    /// Read --logs as a regular expression.
    #[arg(long, requires = "logs")]
    pub regex: bool,

    /// Matching lines that fire it. 5 by default.
    #[arg(long, requires = "logs")]
    pub count: Option<u32>,

    /// Within how many minutes the lines must appear. 5 by default.
    #[arg(long, requires = "logs")]
    pub minutes: Option<u32>,

    /// Requests the five minutes must hold before judging. 20 by default.
    #[arg(long)]
    pub min_requests: Option<u32>,

    /// Minutes before it may fire again once resolved. 30 by default.
    #[arg(long)]
    pub cooldown: Option<u32>,

    #[arg(long)]
    pub name: Option<String>,
}

#[derive(Args)]
pub struct AlertEditArgs {
    pub project: String,

    /// Its name or id, as `alerts list` shows it.
    pub alert: String,

    #[arg(long)]
    pub name: Option<String>,

    /// What a log alert looks for.
    #[arg(long)]
    pub pattern: Option<String>,

    /// Read the pattern as a regular expression.
    #[arg(long, conflicts_with = "substring")]
    pub regex: bool,

    /// Read the pattern as plain text.
    #[arg(long)]
    pub substring: bool,

    /// Lines, percentage or milliseconds, by the alert's kind.
    #[arg(long)]
    pub threshold: Option<f64>,

    /// The window of a log alert.
    #[arg(long)]
    pub minutes: Option<u32>,

    #[arg(long)]
    pub min_requests: Option<u32>,

    #[arg(long)]
    pub cooldown: Option<u32>,
}

pub async fn run(client: &ApiClient, command: AlertCommand, format: Format) -> Result<()> {
    match command {
        AlertCommand::List { project } => super::list(client, &project, format).await,
        AlertCommand::Add(args) => {
            let kind = match (&args.logs, args.error_rate, args.latency) {
                (Some(pattern), _, _) => super::AlertKind::Logs(pattern),
                (None, Some(percent), _) => super::AlertKind::ErrorRate(percent),
                (None, None, Some(millis)) => super::AlertKind::Latency(millis),
                (None, None, None) => {
                    return Err(exit::Refused::invalid(
                        "di qué vigilar, con --logs, --error-rate o --latency",
                    )
                    .into())
                }
            };
            super::add(
                client,
                super::AlertDraft {
                    project: &args.project,
                    service: &args.service,
                    kind,
                    regex: args.regex,
                    count: args.count,
                    minutes: args.minutes,
                    min_requests: args.min_requests,
                    cooldown: args.cooldown,
                    name: args.name.as_deref(),
                },
                format,
            )
            .await
        }
        AlertCommand::Edit(args) => {
            super::edit(
                client,
                &args.project,
                &args.alert,
                super::AlertChange {
                    name: args.name.as_deref(),
                    pattern: args.pattern.as_deref(),
                    pattern_kind: if args.regex {
                        Some("regex")
                    } else if args.substring {
                        Some("substring")
                    } else {
                        None
                    },
                    threshold: args.threshold,
                    minutes: args.minutes,
                    min_requests: args.min_requests,
                    cooldown: args.cooldown,
                },
                format,
            )
            .await
        }
        AlertCommand::Rm {
            project,
            alert,
            confirm,
        } => super::remove(client, &project, &alert, confirm.as_deref(), format).await,
        AlertCommand::Pause { project, alert } => {
            super::switch(client, &project, &alert, false, format).await
        }
        AlertCommand::Resume { project, alert } => {
            super::switch(client, &project, &alert, true, format).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_refuse_an_alert_that_watches_nothing() {
        assert!(Cli::try_parse_from(["fundaia", "alerts", "add", "tienda", "api"]).is_err());
    }

    #[test]
    fn it_should_read_an_error_rate_alert() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "alerts",
            "add",
            "tienda",
            "api",
            "--error-rate",
            "2.5",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Alerts { command: AlertCommand::Add(AlertAddArgs { error_rate: Some(rate), .. }) } if rate == 2.5
        ));
    }
}
