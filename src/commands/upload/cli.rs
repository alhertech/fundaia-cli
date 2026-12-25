use clap::Args;

use crate::commands::flags::ReleaseFlags;

#[derive(Args)]
pub struct UpArgs {
    pub project: String,
    pub service: String,

    /// Which directory to send, the current one by default.
    #[arg(long, default_value = ".")]
    pub path: String,

    /// Store the code without deploying it.
    #[arg(long = "no-deploy")]
    pub no_deploy: bool,

    /// Send it and return, without watching the pipeline.
    #[arg(long)]
    pub detach: bool,

    #[command(flatten)]
    pub release: ReleaseFlags,
}
