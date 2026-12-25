use anyhow::Result;
use clap::Subcommand;

use crate::api::client::ApiClient;
use crate::commands::flags::either;
use crate::output::Format;

#[derive(Subcommand)]
pub enum TasksCommand {
    /// Every task of a service, with when it runs, when it goes next and how it last went.
    List { project: String, service: String },

    /// Schedule a command, for example `fundaia tasks add tienda api limpiar "0 3 * * *" -- node cleanup.js`.
    ///
    /// Five-field cron in UTC. It runs with `sh -c` in the running container,
    /// fifteen minutes at most; a sleeping service is woken for it.
    Add {
        project: String,
        service: String,
        name: String,
        schedule: String,

        /// What to run, after `--`.
        #[arg(last = true, required = true)]
        command: Vec<String>,

        /// Create it paused, so nothing runs until `tasks edit --resume`.
        #[arg(long)]
        paused: bool,
    },

    /// Change its name, schedule or command, or pause and resume it.
    Edit {
        project: String,
        service: String,
        task: String,

        #[arg(long)]
        name: Option<String>,

        #[arg(long)]
        schedule: Option<String>,

        /// A new command, after `--`.
        #[arg(last = true)]
        command: Vec<String>,

        #[arg(long, conflicts_with = "resume")]
        pause: bool,

        #[arg(long)]
        resume: bool,
    },

    /// Remove it and the record of its runs.
    Rm {
        project: String,
        service: String,
        task: String,
    },

    /// Run it now and follow it to the end, printing its output.
    Run {
        project: String,
        service: String,
        task: String,

        /// Answer as soon as it starts.
        #[arg(long)]
        no_wait: bool,
    },

    /// Its last twenty runs, and the output of the newest.
    Runs {
        project: String,
        service: String,
        task: String,
    },
}

pub async fn run(client: &ApiClient, command: TasksCommand, format: Format) -> Result<()> {
    match command {
        TasksCommand::List { project, service } => {
            super::list(client, &project, &service, format).await
        }
        TasksCommand::Add {
            project,
            service,
            name,
            schedule,
            command,
            paused,
        } => {
            super::add(
                client,
                super::AddRequest {
                    project: &project,
                    service: &service,
                    name: &name,
                    schedule: &schedule,
                    command: &command,
                    paused,
                },
                format,
            )
            .await
        }
        TasksCommand::Edit {
            project,
            service,
            task,
            name,
            schedule,
            command,
            pause,
            resume,
        } => {
            super::edit(
                client,
                super::EditRequest {
                    project: &project,
                    service: &service,
                    task: &task,
                    name: name.as_deref(),
                    schedule: schedule.as_deref(),
                    command: &command,
                    enabled: either(resume, pause),
                },
                format,
            )
            .await
        }
        TasksCommand::Rm {
            project,
            service,
            task,
        } => super::remove(client, &project, &service, &task, format).await,
        TasksCommand::Run {
            project,
            service,
            task,
            no_wait,
        } => super::run(client, &project, &service, &task, !no_wait, format).await,
        TasksCommand::Runs {
            project,
            service,
            task,
        } => super::runs(client, &project, &service, &task, format).await,
    }
}
