use clap::Args;

#[derive(Args)]
pub struct DiagnoseArgs {
    pub project: String,

    /// One service. Without it, the verdict of the whole project, like `health`.
    pub service: Option<String>,

    /// Bring what the verdict rests on too, which is the service, its last deployments,
    /// the log of the step that failed, its incidents and its usage.
    #[arg(long, short, requires = "service")]
    pub evidence: bool,
}

#[derive(Args)]
pub struct GrepArgs {
    pub project: String,

    /// What the line contains, 2 to 200 characters. Case-insensitive.
    pub text: String,

    /// Only one service.
    #[arg(long)]
    pub service: Option<String>,

    #[arg(long, value_parser = ["debug", "info", "warn", "error"])]
    pub level: Option<String>,

    #[arg(long, value_parser = ["build", "deploy", "runtime", "system"])]
    pub stream: Option<String>,

    /// How far back, 24 by default and 168 at most.
    #[arg(long)]
    pub hours: Option<u32>,

    /// How many lines, 100 by default and 500 at most.
    #[arg(long, short = 'n')]
    pub limit: Option<u32>,
}
