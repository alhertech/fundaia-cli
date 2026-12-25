use anyhow::Result;
use clap::Subcommand;

use crate::api::client::ApiClient;
use crate::output::Format;

#[derive(Subcommand)]
pub enum WorkflowCommand {
    /// The workflow files found in the project's repositories, per branch.
    List {
        project: String,
        /// Look at every branch again first. Slow, since it makes one fetch per repository.
        #[arg(long)]
        refresh: bool,
    },

    /// Recent runs, newest first.
    Runs {
        project: String,
        /// Only the runs of one file, e.g. `.fundaia/workflows/ci.yml`.
        #[arg(long)]
        path: Option<String>,
        /// Only the runs of one commit. A short sha works.
        #[arg(long)]
        commit: Option<String>,
        /// How many, 30 by default.
        #[arg(long, default_value_t = 30)]
        limit: u32,
    },

    /// Start a workflow by hand at the current head of its branch, and return at once.
    Run {
        project: String,
        /// The workflow file, as `list` shows it.
        path: String,
        /// Which branch, when the file exists on several the project follows.
        #[arg(long)]
        branch: Option<String>,
        /// A `workflow_dispatch` input, as NAME=value. Repeat for several.
        #[arg(long = "input")]
        inputs: Vec<String>,
    },

    /// One run with its jobs, by the id `runs` shows.
    Show { run_id: String },

    /// What one job printed, by the id `show` shows.
    Logs { job_id: String },

    /// Stop a run that is queued or running.
    Cancel { run_id: String },

    /// The same commit, file and inputs again, as a new run.
    Rerun { run_id: String },

    /// Runs, success rate, durations, failing streak and flakiness, per workflow.
    Stats {
        project: String,
        /// How many recent runs to read.
        #[arg(long, default_value_t = 100)]
        limit: u32,
    },

    /// Wait for a run to end. Non-zero when it did not succeed.
    Wait {
        run_id: String,
        /// Give up after this many seconds.
        #[arg(long, value_name = "SECS", default_value_t = 600)]
        timeout: u64,
    },

    /// Download the artifact archive a job kept, as a .tar.gz.
    Artifact {
        job_id: String,
        /// Where to write it; `<job id>.tar.gz` in this directory by default.
        #[arg(long)]
        into: Option<String>,
    },
}

pub async fn run(client: &ApiClient, command: WorkflowCommand, format: Format) -> Result<()> {
    match command {
        WorkflowCommand::List { project, refresh } => {
            super::list(client, &project, refresh, format).await
        }
        WorkflowCommand::Runs {
            project,
            path,
            commit,
            limit,
        } => {
            super::runs(
                client,
                &project,
                path.as_deref(),
                commit.as_deref(),
                limit,
                format,
            )
            .await
        }
        WorkflowCommand::Run {
            project,
            path,
            branch,
            inputs,
        } => super::run(client, &project, &path, branch.as_deref(), &inputs, format).await,
        WorkflowCommand::Show { run_id } => super::show(client, &run_id, format).await,
        WorkflowCommand::Logs { job_id } => super::logs(client, &job_id, format).await,
        WorkflowCommand::Cancel { run_id } => super::cancel(client, &run_id, format).await,
        WorkflowCommand::Rerun { run_id } => super::rerun(client, &run_id, format).await,
        WorkflowCommand::Stats { project, limit } => {
            super::stats(client, &project, limit, format).await
        }
        WorkflowCommand::Wait { run_id, timeout } => {
            super::wait(client, &run_id, timeout, format).await
        }
        WorkflowCommand::Artifact { job_id, into } => {
            super::artifact(client, &job_id, into.as_deref(), format).await
        }
    }
}
