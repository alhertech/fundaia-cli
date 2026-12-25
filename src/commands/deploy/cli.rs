use clap::Args;

use crate::commands::flags::{ProtectedFlag, ReleaseFlags};

#[derive(Args)]
pub struct DeployArgs {
    pub project: String,
    pub service: String,

    /// Reuse the current image instead of building.
    #[arg(long)]
    pub restart: bool,

    /// Build again even when an identical image of the same commit was already
    /// built, for a dependency that moved under the same lockfile. Only for a
    /// service built from code.
    #[arg(long = "no-cache", conflicts_with = "restart")]
    pub no_cache: bool,

    /// Start it and return, without watching.
    #[arg(long)]
    pub detach: bool,

    #[command(flatten)]
    pub release: ReleaseFlags,
}

#[derive(Args)]
pub struct RedeployArgs {
    pub project: String,
    pub service: String,
    /// The number shown by `history`.
    pub number: u32,

    #[command(flatten)]
    pub release: ReleaseFlags,
}

#[derive(Args)]
pub struct RollbackArgs {
    pub project: String,
    pub service: String,
    /// The number shown by `history`.
    pub number: u32,

    #[command(flatten)]
    pub protected: ProtectedFlag,
}
