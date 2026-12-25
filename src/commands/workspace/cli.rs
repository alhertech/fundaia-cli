use anyhow::Result;
use clap::Subcommand;

use crate::api::client::ApiClient;
use crate::commands::billing;
use crate::output::Format;

#[derive(Subcommand)]
pub enum WorkspaceCommand {
    /// The spaces you are in.
    List,

    /// Who shares a space, and who has been invited to.
    #[command(alias = "who")]
    Members { workspace: Option<String> },

    /// The prepaid credit the agents of a space run on.
    #[command(alias = "saldo")]
    Credits { workspace: Option<String> },

    /// La facturación de un espacio en este periodo, con su plan, lo consumido,
    /// lo incluido, el exceso, la previsión al cerrar el periodo y el desglose
    /// por servicio con su salida a internet.
    #[command(alias = "facturacion")]
    Billing {
        /// El espacio, por su id, slug o nombre. Sin él, el primero.
        #[arg(value_name = "ESPACIO")]
        workspace: Option<String>,
    },

    /// Withdraw from the platform subscription within 14 days of starting it (EU right of
    /// withdrawal). It is cancelled at once and the days not used are refunded.
    #[command(alias = "desistir")]
    Withdraw {
        workspace: Option<String>,

        /// The space's slug or name, to show you mean it.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Invite somebody by email, or send a pending invitation again with a new week to accept it.
    /// The link in the earlier email stops working.
    Invite {
        email: String,

        #[arg(long)]
        workspace: Option<String>,

        /// Let them invite others too.
        #[arg(long)]
        admin: bool,
    },

    /// Withdraw an invitation that has not been accepted.
    Revoke {
        /// The id shown by `members`.
        invitation_id: String,

        #[arg(long)]
        workspace: Option<String>,
    },

    /// Remove somebody from the space.
    Remove {
        /// The user id shown by `members`.
        user_id: String,

        #[arg(long)]
        workspace: Option<String>,
    },

    /// Whether a space is closing, until when its data can be downloaded, and
    /// how long its billing is kept.
    Closure { workspace: Option<String> },

    /// Close a space. Its services stop now and, 30 days later, its projects,
    /// volumes and copies are deleted. Billing is kept six years. Admins only.
    Close {
        workspace: String,

        /// The space's name or slug, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Undo `close` while its 30 days run. A space whose subscription ended
    /// reopens by subscribing again.
    Reopen { workspace: String },

    /// Require a second factor of every member (`on`) or stop (`off`).
    ///
    /// Members without a passkey or a TOTP reach none of the space's projects
    /// until they add one; `members` shows who has one. Admins only.
    #[command(name = "2fa")]
    SecondFactor {
        #[arg(value_parser = ["on", "off"])]
        switch: String,

        #[arg(long)]
        workspace: Option<String>,
    },
}

pub async fn run(client: &ApiClient, command: WorkspaceCommand, format: Format) -> Result<()> {
    match command {
        WorkspaceCommand::List => super::list(client, format).await,
        WorkspaceCommand::SecondFactor { switch, workspace } => {
            super::require_second_factor(client, workspace.as_deref(), switch == "on", format).await
        }
        WorkspaceCommand::Closure { workspace } => {
            super::closure(client, workspace.as_deref(), format).await
        }
        WorkspaceCommand::Close { workspace, confirm } => {
            super::close(client, &workspace, confirm.as_deref(), format).await
        }
        WorkspaceCommand::Reopen { workspace } => super::reopen(client, &workspace, format).await,
        WorkspaceCommand::Members { workspace } => {
            super::members(client, workspace.as_deref(), format).await
        }
        WorkspaceCommand::Billing { workspace } => {
            billing::show(client, workspace.as_deref(), format).await
        }
        WorkspaceCommand::Credits { workspace } => {
            super::credits(client, workspace.as_deref(), format).await
        }
        WorkspaceCommand::Withdraw { workspace, confirm } => {
            super::withdraw(client, workspace.as_deref(), confirm.as_deref(), format).await
        }
        WorkspaceCommand::Invite {
            email,
            workspace,
            admin,
        } => super::invite(client, workspace.as_deref(), &email, admin, format).await,
        WorkspaceCommand::Revoke {
            invitation_id,
            workspace,
        } => super::revoke(client, workspace.as_deref(), &invitation_id, format).await,
        WorkspaceCommand::Remove { user_id, workspace } => {
            super::remove(client, workspace.as_deref(), &user_id, format).await
        }
    }
}
