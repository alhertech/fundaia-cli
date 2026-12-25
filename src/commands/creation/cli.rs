use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::output::Format;

#[derive(Args)]
pub struct NewArgs {
    pub project: String,
    pub name: String,

    /// A GitHub repository, as `owner/name`.
    #[arg(long)]
    pub repo: Option<String>,

    /// A container image.
    #[arg(long)]
    pub image: Option<String>,

    /// A component from the catalogue (a database, a bucket or Claude Code).
    /// `fundaia templates` lists the ones this account may add.
    #[arg(long)]
    pub template: Option<String>,

    /// Build from code you upload, with no repository anywhere.
    ///
    /// The service is created empty and waits until `fundaia up`, run from the
    /// project's directory, sends the code and deploys it.
    #[arg(long)]
    pub upload: bool,

    #[arg(long, default_value = "main")]
    pub branch: String,

    /// Services it should be able to talk to, by name.
    #[arg(long = "connect-to", value_delimiter = ',')]
    pub connect_to: Vec<String>,

    /// Create it without starting it.
    ///
    /// Creating a service deploys it, because that is what adding one asks for.
    /// This is for the service that cannot start until somebody types a
    /// variable it has no way to guess, where deploying on sight buys a failed
    /// build instead of an empty node.
    #[arg(long = "no-deploy")]
    pub no_deploy: bool,

    /// For `--template claude-code`, the token `claude setup-token` prints.
    ///
    /// The component spends the subscription behind it, and cannot be
    /// created without one. Left out, it is asked for at the keyboard
    /// (with the echo off; a pipe or --json gets an error naming this
    /// flag), except by whoever administers the instance, whose
    /// components run on the server's own token and who is never asked.
    /// `fundaia agent` changes it later.
    #[arg(long = "setup-token")]
    pub setup_token: Option<String>,

    /// For `--template claude-code`, which model. `fundaia templates` lists
    /// them; default claude-sonnet-5.
    #[arg(long)]
    pub model: Option<String>,

    /// For `--template claude-code`, how hard it thinks (low, medium, high,
    /// xhigh or max). Default high.
    #[arg(long)]
    pub effort: Option<String>,
}

#[derive(Args)]
pub struct ImportArgs {
    /// The manifest (`.json`) or the docker-compose (`.yml`, `.yaml`).
    pub file: String,

    /// Another name, when the original's is taken here.
    #[arg(long)]
    pub name: Option<String>,

    /// Which shared space it belongs to. Yours, if you say nothing.
    #[arg(long)]
    pub workspace: Option<String>,

    /// Deploy every service once written.
    #[arg(long)]
    pub deploy: bool,

    /// For a docker-compose, add its services to this project, in `--env`,
    /// instead of making a new one.
    #[arg(long)]
    pub project: Option<String>,

    /// For a docker-compose, the GitHub repository (`owner/name`) its `build:`
    /// services are built from, each from its build context. Without it they
    /// are skipped and said.
    #[arg(long)]
    pub repo: Option<String>,

    /// For a docker-compose, the repository's branch. Default main.
    #[arg(long)]
    pub branch: Option<String>,
}

#[derive(Subcommand)]
pub enum StackCommand {
    /// Every stack on offer, with its services and the memory it asks for.
    List,

    /// Put a stack in a project that exists, in `--env`, with its services,
    /// their generated passwords, the references between them, volumes and a
    /// hostname for the one it publishes. A name already taken gets a suffix.
    Add {
        project: String,

        /// Its key, from `fundaia stack list`.
        stack: String,

        /// Make it without deploying it.
        #[arg(long = "no-deploy")]
        no_deploy: bool,
    },

    /// A new project made from a stack.
    New {
        /// Its key, from `fundaia stack list`.
        stack: String,

        /// The project's name. The stack's, if you say nothing.
        #[arg(long)]
        name: Option<String>,

        /// Which shared space it belongs to. Yours, if you say nothing.
        #[arg(long)]
        workspace: Option<String>,

        /// Make it without deploying it.
        #[arg(long = "no-deploy")]
        no_deploy: bool,
    },
}

pub async fn stack(client: &ApiClient, command: StackCommand, format: Format) -> Result<()> {
    match command {
        StackCommand::List => super::list_stacks(client, format).await,
        StackCommand::Add {
            project,
            stack,
            no_deploy,
        } => {
            super::add_stack(
                client,
                super::StackRequest {
                    key: &stack,
                    project: Some(&project),
                    name: None,
                    workspace: None,
                    deploy: !no_deploy,
                },
                format,
            )
            .await
        }
        StackCommand::New {
            stack,
            name,
            workspace,
            no_deploy,
        } => {
            super::add_stack(
                client,
                super::StackRequest {
                    key: &stack,
                    project: None,
                    name: name.as_deref(),
                    workspace: workspace.as_deref(),
                    deploy: !no_deploy,
                },
                format,
            )
            .await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_read_the_repository_a_compose_file_builds_from() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "import",
            "docker-compose.yml",
            "--repo",
            "pepito/tienda",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Import(ImportArgs { repo: Some(repo), .. }) if repo == "pepito/tienda"
        ));
    }

    #[test]
    fn it_should_read_a_stack_added_to_a_project() {
        let cli = Cli::try_parse_from(["fundaia", "stack", "add", "tienda", "wordpress"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Stack { command: StackCommand::Add { stack, .. } } if stack == "wordpress"
        ));
    }
}
