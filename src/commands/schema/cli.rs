use clap::Args;

#[derive(Args)]
pub struct SchemaArgs {
    /// Only this command and what is under it, such as `logs` or `variables set`.
    pub command: Vec<String>,

    /// One line per command, with its shape, what it does and its effect.
    #[arg(long)]
    pub brief: bool,
}
