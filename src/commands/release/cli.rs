use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::commands::flags::ProtectedFlag;
use crate::output::Format;

#[derive(Subcommand)]
pub enum FreezeCommand {
    /// Whether `--env`'s environment is frozen now, until when and why, the
    /// next window, every freeze of the project and what waits for it to end.
    Status { project: String },

    /// Freeze from now until a moment, for a duration or until lifted.
    Now(FreezeNowArgs),

    /// Freeze on a recurring window, in local time, such as `V 18:00 - L 08:00`
    /// or `L-V 22:00-06:00`. Several separated by `;`.
    Window(FreezeWindowArgs),

    /// End a freeze now, or remove a window, by the id `status` prints.
    Lift { project: String, freeze: String },
}

#[derive(Args)]
pub struct FreezeNowArgs {
    pub project: String,

    /// Why, in one sentence. Whoever tries to deploy reads it.
    #[arg(long)]
    pub reason: String,

    /// When it ends, as `2026-10-20 08:00` (local time), an ISO date with its
    /// zone, or a duration (`30m`, `4h`, `2d`). Until lifted, unless said.
    #[arg(long)]
    pub until: Option<String>,

    /// The zone of `--until`. Europe/Madrid unless said.
    #[arg(long)]
    pub timezone: Option<String>,

    /// Only `--env`'s environment (or the default one), not the whole project.
    #[arg(long = "env-only")]
    pub env_only: bool,
}

#[derive(Args)]
pub struct FreezeWindowArgs {
    pub project: String,

    /// The window, such as `V 18:00 - L 08:00` or `L-V 22:00-06:00`.
    pub window: String,

    /// Why, in a sentence.
    #[arg(long)]
    pub reason: String,

    /// When the window stops repeating. For ever, unless said.
    #[arg(long)]
    pub until: Option<String>,

    /// The zone of the window's hours. Europe/Madrid unless said.
    #[arg(long)]
    pub timezone: Option<String>,

    /// Only `--env`'s environment (or the default one), not the whole project.
    #[arg(long = "env-only")]
    pub env_only: bool,
}

#[derive(Subcommand)]
pub enum ScheduleCommand {
    /// What is scheduled on a service, when it runs next and how it last went.
    List { project: String, service: String },

    /// Schedule `restart`, `deploy`, `sleep` or `wake`, once with `--at` or
    /// repeating with `--cron` (five fields, UTC, at most every 15 minutes).
    Add(ScheduleAddArgs),

    /// Remove one, by the id `list` prints.
    Rm {
        project: String,
        service: String,
        action: String,
    },
}

#[derive(Args)]
pub struct ScheduleAddArgs {
    pub project: String,
    pub service: String,

    #[arg(value_parser = ["restart", "deploy", "sleep", "wake"])]
    pub action: String,

    /// Once, at `2026-10-20 22:00` in local time, an ISO date with its zone, or
    /// a duration from now (`2h`).
    #[arg(long, conflicts_with = "cron", required_unless_present = "cron")]
    pub at: Option<String>,

    /// Repeating, with a five-field cron expression in UTC.
    #[arg(long)]
    pub cron: Option<String>,

    /// The zone of `--at`. Europe/Madrid unless said.
    #[arg(long)]
    pub timezone: Option<String>,

    #[command(flatten)]
    pub protected: ProtectedFlag,
}

#[derive(Subcommand)]
pub enum AutoPromoteCommand {
    /// The project's rules, and how each was last checked.
    List { project: String },

    /// When `from` has been live and healthy for `--minutes`, promote it to `to`.
    Add(AutoPromoteArgs),

    /// Stop promoting on its own, by the rule id `list` prints.
    Rm { project: String, rule: String },
}

#[derive(Args)]
pub struct AutoPromoteArgs {
    pub project: String,

    /// The environment that deploys first, such as staging.
    pub from: String,

    /// The environment that receives it, such as production.
    pub to: String,

    /// Only these services, by name. Every one in both, unless said.
    pub services: Vec<String>,

    /// How long live and healthy in `from` before promoting. 10 unless said.
    #[arg(long)]
    pub minutes: Option<u32>,

    #[command(flatten)]
    pub protected: ProtectedFlag,
}

pub async fn freeze(client: &ApiClient, command: FreezeCommand, format: Format) -> Result<()> {
    match command {
        FreezeCommand::Status { project } => super::status(client, &project, format).await,
        FreezeCommand::Now(arguments) => {
            super::freeze(
                client,
                super::FreezeRequest {
                    project: &arguments.project,
                    reason: &arguments.reason,
                    until: arguments.until.as_deref(),
                    window: None,
                    timezone: arguments.timezone.as_deref(),
                    env_only: arguments.env_only,
                },
                format,
            )
            .await
        }
        FreezeCommand::Window(arguments) => {
            super::freeze(
                client,
                super::FreezeRequest {
                    project: &arguments.project,
                    reason: &arguments.reason,
                    until: arguments.until.as_deref(),
                    window: Some(&arguments.window),
                    timezone: arguments.timezone.as_deref(),
                    env_only: arguments.env_only,
                },
                format,
            )
            .await
        }
        FreezeCommand::Lift { project, freeze } => {
            super::lift(client, &project, &freeze, format).await
        }
    }
}

pub async fn schedule(client: &ApiClient, command: ScheduleCommand, format: Format) -> Result<()> {
    match command {
        ScheduleCommand::List { project, service } => {
            super::actions(client, &project, &service, format).await
        }
        ScheduleCommand::Add(arguments) => super::schedule(client, &arguments, format).await,
        ScheduleCommand::Rm {
            project,
            service,
            action,
        } => super::unschedule(client, &project, &service, &action, format).await,
    }
}
