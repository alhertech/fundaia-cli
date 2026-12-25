use anyhow::Result;
use clap::Subcommand;

use crate::api::client::ApiClient;
use crate::output::Format;

#[derive(Subcommand)]
pub enum DataCommand {
    /// The tables and views (or collections), with an estimated row count.
    Tables { project: String, service: String },

    /// One read-only statement, first rows back. Two statements are refused.
    Query {
        project: String,
        service: String,
        /// `SELECT …`, or for MongoDB `{"find": "users"}`. Quote it for the
        /// shell; `-` reads it from stdin.
        sql: String,

        /// Rows to print, at most 200.
        #[arg(long, short = 'n')]
        limit: Option<u64>,
    },

    /// One statement that changes data (UPDATE, INSERT, DELETE, ALTER, or a
    /// MongoDB command), committed.
    ///
    /// Run it with `--preview` first. The statement executes and is undone, and
    /// the count printed is exactly what the real run would touch. MongoDB,
    /// ClickHouse and MySQL schema changes cannot be undone, so their preview
    /// runs nothing and says so. The real run needs `--confirm <service>` and is
    /// written in the project's history with the statement. There is no undo.
    Run {
        project: String,
        service: String,
        /// The statement. Quote it for the shell; `-` reads it from stdin.
        sql: String,

        /// Execute and undo, printing what would have happened.
        #[arg(long)]
        preview: bool,

        /// The service's name or slug, repeated. Required unless --preview.
        #[arg(long)]
        confirm: Option<String>,
    },
}

pub async fn run(client: &ApiClient, command: DataCommand, format: Format) -> Result<()> {
    match command {
        DataCommand::Tables { project, service } => {
            super::tables(client, &project, &service, format).await
        }
        DataCommand::Query {
            project,
            service,
            sql,
            limit,
        } => super::query(client, &project, &service, &sql, limit, format).await,
        DataCommand::Run {
            project,
            service,
            sql,
            preview,
            confirm,
        } => {
            super::run(
                client,
                &project,
                &service,
                &sql,
                preview,
                confirm.as_deref(),
                format,
            )
            .await
        }
    }
}
