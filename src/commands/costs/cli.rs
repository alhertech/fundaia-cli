use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::output::Format;

#[derive(Args)]
pub struct CostsArgs {
    /// A project; the whole workspace without one.
    pub project: Option<String>,

    /// The workspace, when no project is named. Your first one by default.
    #[arg(long)]
    pub workspace: Option<String>,
}

#[derive(Args)]
pub struct BudgetArgs {
    pub project: String,

    /// Euros per month, like `25` or `25,50`; `off` removes the budget.
    pub amount: Option<String>,

    /// What to do at 100 %, either only tell (`notify`) or also put the
    /// applications to sleep (`sleep`).
    #[arg(long, value_parser = ["notify", "sleep"])]
    pub action: Option<String>,
}

#[derive(Args)]
pub struct SavingsArgs {
    /// A project; the whole workspace without one.
    pub project: Option<String>,

    /// `apply` resolves a recommendation, `dismiss` hides it.
    #[arg(value_parser = ["apply", "dismiss"])]
    pub verb: Option<String>,

    /// The recommendation, as the list shows it.
    pub id: Option<String>,

    /// The workspace, when no project is named.
    #[arg(long)]
    pub workspace: Option<String>,

    /// Which of its actions to apply. The one that destroys nothing by
    /// default.
    #[arg(long)]
    pub action: Option<String>,

    /// The environment's slug, typed back, to delete it.
    #[arg(long)]
    pub confirm: Option<String>,
}

#[derive(Subcommand)]
pub enum DigestCommand {
    /// The digest of the last finished week, as it would be emailed.
    Preview {
        #[arg(long)]
        workspace: Option<String>,
    },

    /// Email it to yourself now.
    Send {
        #[arg(long)]
        workspace: Option<String>,
    },

    /// Receive it every Monday.
    On {
        #[arg(long)]
        workspace: Option<String>,
    },

    /// Stop receiving it.
    Off {
        #[arg(long)]
        workspace: Option<String>,
    },
}

pub async fn digest(client: &ApiClient, command: DigestCommand, format: Format) -> Result<()> {
    match command {
        DigestCommand::Preview { workspace } => {
            super::digest_preview(client, workspace.as_deref(), format).await
        }
        DigestCommand::Send { workspace } => {
            super::digest_send(client, workspace.as_deref(), format).await
        }
        DigestCommand::On { workspace } => {
            super::digest_switch(client, workspace.as_deref(), true, format).await
        }
        DigestCommand::Off { workspace } => {
            super::digest_switch(client, workspace.as_deref(), false, format).await
        }
    }
}
