use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::commands::flags::ReleaseFlags;
use crate::commands::release::cli::AutoPromoteCommand;
use crate::commands::{release, servers};
use crate::output::Format;

#[derive(Subcommand)]
pub enum EnvCommand {
    /// Create one, as a copy of another environment or empty.
    ///
    /// A copy carries every service with its settings, its source, its
    /// variables (secrets encrypted again, references pointed at the copies,
    /// databases with new passwords) and volumes at the same paths, never the
    /// data in them, and no hostname. A public service gets a new one with the
    /// environment in it. The copies deploy, providers first.
    New {
        project: String,
        name: String,

        /// The environment to copy. The default one, unless said.
        #[arg(long, conflicts_with = "empty")]
        from: Option<String>,

        /// Create it with nothing in it.
        #[arg(long)]
        empty: bool,

        /// Copy the services without deploying them.
        #[arg(long = "no-deploy")]
        no_deploy: bool,

        /// Delete it on its own after this long, such as 48h, 7d or 2w (an hour
        /// to a year). It never expires unless said.
        #[arg(long)]
        ttl: Option<String>,
    },

    /// Change its name. Its slug, and every address in it, stays.
    Rename {
        project: String,
        #[arg(id = "target_environment", value_name = "ENVIRONMENT")]
        environment: String,
        name: String,
    },

    /// Delete it, with everything in it (services, containers, volumes and
    /// their data, backups and hostnames). The default one cannot be deleted.
    Rm {
        project: String,
        #[arg(id = "target_environment", value_name = "ENVIRONMENT")]
        environment: String,

        /// The environment's name or slug, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Which server an environment runs on, and how its last move went.
    Server {
        project: String,
        #[arg(id = "target_environment", value_name = "ENVIRONMENT")]
        environment: String,
    },

    /// Move an environment to another server. Services with data stop and their
    /// volumes are copied, then everything is redeployed there from the same
    /// commit or image, and the old containers drain and stop.
    Move {
        project: String,
        #[arg(id = "target_environment", value_name = "ENVIRONMENT")]
        environment: String,

        /// The server to move it to.
        #[arg(long)]
        to: String,

        /// Wait until the move finishes.
        #[arg(long)]
        wait: bool,
    },

    /// Make it delete itself, with everything in it, after a while.
    ///
    /// Counted from now, such as 48h, 7d or 2w (an hour to a year), or `never`
    /// to take the expiry away. The default environment never expires.
    Expire {
        project: String,
        #[arg(id = "target_environment", value_name = "ENVIRONMENT")]
        environment: String,

        /// How long it lives from now, or `never`.
        ttl: String,
    },

    /// Deploy in one environment the images another one runs, building
    /// nothing.
    ///
    /// Every service present in both (or the ones named) starts exactly the
    /// image the origin serves today, providers first. Variables do not travel,
    /// because each environment keeps its own. A service with no live
    /// deployment in the origin, or one already running that image, is left
    /// alone and says why. `--dry-run` shows what would change.
    Promote(PromoteArgs),

    /// Replace the data of one environment's volumes with another's.
    ///
    /// Volume by volume, at the same mount path. The target's volumes are
    /// backed up first, its service is stopped while its data is written and
    /// started again after. The origin keeps running. The target's name, typed
    /// back with `--confirm`, is required (its exact name for the default
    /// environment).
    CopyData(CopyDataArgs),

    /// Compare the variables of two environments, service by service.
    ///
    /// Keys only in one, keys whose values differ and how many match. A
    /// secret is compared by a fingerprint and never shown.
    Diff {
        project: String,
        from: String,
        to: String,
    },

    /// Copy one service into an environment that does not have it yet.
    Copy {
        project: String,
        service: String,

        /// Where it is copied from. `--env`, or the default one, unless said.
        #[arg(long)]
        from: Option<String>,

        /// Where it is copied to.
        #[arg(long)]
        to: String,

        /// Copy it without deploying it.
        #[arg(long = "no-deploy")]
        no_deploy: bool,
    },

    /// Make an environment require server labels, such as `region=eu` or `ssd`,
    /// so its placement, moves, drains, failovers and rebalances only pick
    /// servers carrying every one. It does not move by itself.
    Require {
        project: String,
        #[arg(id = "target_environment", value_name = "ENVIRONMENT")]
        environment: String,

        /// The labels it requires, replacing the ones it had.
        #[arg(required_unless_present = "clear", conflicts_with = "clear")]
        labels: Vec<String>,

        /// Require nothing again.
        #[arg(long)]
        clear: bool,
    },

    /// Promote one environment to another on its own when it deploys well.
    #[command(name = "auto-promote")]
    AutoPromote {
        #[command(subcommand)]
        command: AutoPromoteCommand,
    },

    /// Ask for the environment's name typed back (`--confirm`) before any
    /// deploy, restart, rollback, stop, bulk action, variable change, backup
    /// restore or volume removal in it, from here, the web or MCP.
    Protect {
        project: String,
        #[arg(id = "target_environment", value_name = "ENVIRONMENT")]
        environment: String,
    },

    /// Take the protection off. Needs its name typed back.
    Unprotect {
        project: String,
        #[arg(id = "target_environment", value_name = "ENVIRONMENT")]
        environment: String,

        /// The environment's name or slug, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },
}

#[derive(Args)]
pub struct PromoteArgs {
    pub project: String,

    /// The environment whose images are promoted, such as staging.
    pub from: String,

    /// The environment that receives them, such as production.
    pub to: String,

    /// Only these services, by name. Every one in both, unless said.
    pub services: Vec<String>,

    /// Show what would change, from which commit to which, and change
    /// nothing.
    #[arg(long = "dry-run")]
    pub dry_run: bool,

    #[command(flatten)]
    pub release: ReleaseFlags,
}

#[derive(Args)]
pub struct CopyDataArgs {
    pub project: String,

    /// The environment whose data is copied.
    pub from: String,

    /// The environment whose data is replaced.
    pub to: String,

    /// Only these services, by name. Every one with a volume, unless said.
    pub services: Vec<String>,

    /// The target environment's name or slug, typed back.
    #[arg(long)]
    pub confirm: Option<String>,

    /// Show what would be copied, and copy nothing.
    #[arg(long = "dry-run")]
    pub dry_run: bool,
}

pub async fn run(client: &ApiClient, command: EnvCommand, format: Format) -> Result<()> {
    match command {
        EnvCommand::Server {
            project,
            environment,
        } => servers::environment_server(client, &project, &environment, format).await,
        EnvCommand::Move {
            project,
            environment,
            to,
            wait,
        } => servers::move_environment(client, &project, &environment, &to, wait, format).await,
        EnvCommand::New {
            project,
            name,
            from,
            empty,
            no_deploy,
            ttl,
        } => {
            super::create(
                client,
                super::EnvironmentRequest {
                    project: &project,
                    name: &name,
                    from: from.as_deref(),
                    empty,
                    no_deploy,
                    ttl: ttl.as_deref(),
                },
                format,
            )
            .await
        }
        EnvCommand::Expire {
            project,
            environment,
            ttl,
        } => super::expire(client, &project, &environment, &ttl, format).await,
        EnvCommand::Promote(arguments) => {
            super::promote(&arguments.release.applied_to(client), &arguments, format).await
        }
        EnvCommand::CopyData(arguments) => super::copy_data(client, &arguments, format).await,
        EnvCommand::Diff { project, from, to } => {
            super::diff(client, &project, &from, &to, format).await
        }
        EnvCommand::Rename {
            project,
            environment,
            name,
        } => super::rename(client, &project, &environment, &name, format).await,
        EnvCommand::Rm {
            project,
            environment,
            confirm,
        } => super::remove(client, &project, &environment, confirm.as_deref(), format).await,
        EnvCommand::Copy {
            project,
            service,
            from,
            to,
            no_deploy,
        } => {
            super::copy(
                client,
                super::CopyRequest {
                    project: &project,
                    service: &service,
                    from: from.as_deref(),
                    to: &to,
                    no_deploy,
                },
                format,
            )
            .await
        }
        EnvCommand::Require {
            project,
            environment,
            labels,
            clear,
        } => {
            let labels = if clear { Vec::new() } else { labels };
            servers::require_labels(client, &project, &environment, &labels, format).await
        }
        EnvCommand::AutoPromote { command } => match command {
            AutoPromoteCommand::List { project } => {
                release::auto_promotions(client, &project, format).await
            }
            AutoPromoteCommand::Add(arguments) => {
                release::auto_promote(client, &arguments, format).await
            }
            AutoPromoteCommand::Rm { project, rule } => {
                release::remove_auto_promotion(client, &project, &rule, format).await
            }
        },
        EnvCommand::Protect {
            project,
            environment,
        } => release::protect(client, &project, &environment, true, None, format).await,
        EnvCommand::Unprotect {
            project,
            environment,
            confirm,
        } => {
            release::protect(
                client,
                &project,
                &environment,
                false,
                confirm.as_deref(),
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
    fn it_should_refuse_an_environment_both_copied_and_empty() {
        assert!(Cli::try_parse_from([
            "fundaia", "env", "new", "tienda", "staging", "--from", "qa", "--empty"
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_how_long_a_new_environment_lives() {
        let cli = Cli::try_parse_from(["fundaia", "env", "new", "tienda", "demo", "--ttl", "7d"])
            .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::New { ttl: Some(ttl), .. } } if ttl == "7d"
        ));
    }

    #[test]
    fn it_should_read_the_services_a_promotion_is_limited_to() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "env",
            "promote",
            "tienda",
            "staging",
            "production",
            "api",
            "web",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Promote(arguments) } if arguments.services == ["api", "web"]
        ));
    }

    #[test]
    fn it_should_read_a_promotion_that_only_shows_its_plan() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "env",
            "promote",
            "tienda",
            "staging",
            "production",
            "--dry-run",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Promote(arguments) } if arguments.dry_run
        ));
    }

    #[test]
    fn it_should_read_the_confirmation_of_a_data_copy() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "env",
            "copy-data",
            "tienda",
            "production",
            "staging",
            "--confirm",
            "staging",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::CopyData(arguments) } if arguments.confirm.as_deref() == Some("staging")
        ));
    }

    #[test]
    fn it_should_read_an_expiry_taken_away() {
        let cli = Cli::try_parse_from(["fundaia", "env", "expire", "tienda", "staging", "never"])
            .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Expire { ttl, .. } } if ttl == "never"
        ));
    }

    #[test]
    fn it_should_read_the_two_environments_to_compare() {
        let cli =
            Cli::try_parse_from(["fundaia", "env", "diff", "tienda", "production", "staging"])
                .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Diff { from, to, .. } } if from == "production" && to == "staging"
        ));
    }

    #[test]
    fn it_should_read_where_a_service_is_copied_to() {
        let cli =
            Cli::try_parse_from(["fundaia", "env", "copy", "tienda", "api", "--to", "staging"])
                .unwrap();
        assert!(matches!(
            cli.command,
            Command::Env { command: EnvCommand::Copy { to, .. } } if to == "staging"
        ));
    }

    #[test]
    fn it_should_refuse_to_require_nothing_without_saying_clear() {
        assert!(
            Cli::try_parse_from(["fundaia", "env", "require", "tienda", "production"]).is_err()
        );
    }

    #[test]
    fn it_should_refuse_labels_and_clear_together() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "env",
            "require",
            "tienda",
            "production",
            "ssd",
            "--clear",
        ])
        .is_err());
    }
}
