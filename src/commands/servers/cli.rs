use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::output::Format;

#[derive(Subcommand)]
pub enum ServersCommand {
    /// Every server with its state, free memory, CPUs, environments and
    /// containers, plus the moves still running.
    List,

    /// One server, with what it measured last and the environments it holds.
    Show { server: String },

    /// Add a machine to deploy onto. It needs rootless podman with
    /// `systemctl --user enable --now podman.socket`, lingering for that user
    /// and this machine's SSH key authorised. The connection is tried first.
    Add(ServerAddArgs),

    /// Stop placing new environments on a server. What runs there stays.
    Cordon { server: String },

    /// Let a cordoned or drained server take new environments again.
    Uncordon { server: String },

    /// Automatic failover. When the server has not answered for five minutes,
    /// its environments without volumes are redeployed on another.
    Failover {
        server: String,

        #[arg(value_parser = ["on", "off"])]
        switch: String,
    },

    /// Move every environment off a server, one at a time, to whichever other
    /// server has the most free memory, and cordon it.
    Drain {
        server: String,

        /// Only say what would move and where.
        #[arg(long = "dry-run")]
        dry_run: bool,
    },

    /// Forget a server. Refused while it still holds an environment.
    Rm {
        server: String,

        /// The server's name, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },

    /// Put labels on a server, such as `region=eu` or `ssd`, or take them off
    /// with `--rm`. A key keeps one value, so `region=us` replaces `region=eu`.
    /// Environments that require labels only go to servers carrying all of
    /// them.
    Label(ServerLabelArgs),

    /// Spread the environments without volumes so that no server's memory in
    /// use is far above the others. Shows the plan; `--apply` starts the
    /// moves, one at a time.
    Rebalance {
        /// Start the moves instead of only showing them.
        #[arg(long)]
        apply: bool,

        /// The largest acceptable gap in memory used, in percentage points
        /// (5 to 50).
        #[arg(long)]
        threshold: Option<u32>,
    },

    /// A server's memory, disk, containers and CPU over the last hour, day or
    /// week, measured on every heartbeat.
    Metrics {
        server: String,

        #[arg(long, value_parser = ["1h", "24h", "7d"], default_value = "1h")]
        range: String,
    },

    /// The one-liner that prepares a new machine. Run it there with sudo and it
    /// creates the user, enables podman.socket, authorises the platform's SSH
    /// key and prints the connection to add.
    Bootstrap {
        /// The unprivileged user it creates on the machine.
        #[arg(long, default_value = "deploy")]
        user: String,

        /// Print the script itself, to read it or pipe it through ssh.
        #[arg(long)]
        script: bool,
    },

    /// Try a connection without saving anything. It answers with podman's
    /// version and memory on success, and with the exact error and a hint
    /// otherwise.
    Test {
        /// ssh://user@host[:port]/run/user/<uid>/podman/podman.sock
        connection: String,

        /// Path on the platform's machine to the SSH private key. The
        /// platform's own key, then the default one, unless said.
        #[arg(long)]
        identity: Option<String>,
    },
}

#[derive(Args)]
pub struct ServerLabelArgs {
    pub server: String,

    /// Labels to put, such as `region=eu`, `ssd` or `gpu=a100`.
    pub labels: Vec<String>,

    /// Keys to take off, such as `region` or `ssd`.
    #[arg(long = "rm")]
    pub remove: Vec<String>,
}

#[derive(Args)]
pub struct ServerAddArgs {
    /// A short name, in lowercase letters, digits and hyphens.
    pub name: String,

    /// ssh://user@host[:port]/run/user/<uid>/podman/podman.sock
    #[arg(long)]
    pub connection: String,

    /// The server's private address (LAN, WireGuard, Tailscale) that this
    /// machine reaches it on. Containers publish their ports there.
    #[arg(long)]
    pub address: String,

    /// Path on the platform's machine to the SSH private key, when not the
    /// default one.
    #[arg(long)]
    pub identity: Option<String>,

    /// A label for where it is.
    #[arg(long)]
    pub region: Option<String>,

    /// A label to put on it, such as `ssd` or `region=eu`. Repeat it for more.
    #[arg(long = "label")]
    pub labels: Vec<String>,
}

pub async fn run(client: &ApiClient, command: ServersCommand, format: Format) -> Result<()> {
    match command {
        ServersCommand::List => super::list(client, format).await,
        ServersCommand::Show { server } => super::show(client, &server, format).await,
        ServersCommand::Add(args) => super::add(client, &args, format).await,
        ServersCommand::Cordon { server } => super::cordon(client, &server, true, format).await,
        ServersCommand::Uncordon { server } => super::cordon(client, &server, false, format).await,
        ServersCommand::Failover { server, switch } => {
            super::failover(client, &server, switch == "on", format).await
        }
        ServersCommand::Drain { server, dry_run } => {
            super::drain(client, &server, dry_run, format).await
        }
        ServersCommand::Rm { server, confirm } => {
            super::remove(client, &server, confirm.as_deref(), format).await
        }
        ServersCommand::Label(args) => {
            super::label(client, &args.server, &args.labels, &args.remove, format).await
        }
        ServersCommand::Rebalance { apply, threshold } => {
            super::rebalance(client, apply, threshold, format).await
        }
        ServersCommand::Metrics { server, range } => {
            super::metrics(client, &server, &range, format).await
        }
        ServersCommand::Bootstrap { user, script } => {
            super::bootstrap(client, &user, script, format).await
        }
        ServersCommand::Test {
            connection,
            identity,
        } => super::test_connection(client, &connection, identity.as_deref(), format).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_read_the_keys_to_take_off_a_server() {
        let cli = Cli::try_parse_from([
            "fundaia", "servers", "label", "madrid", "ssd", "--rm", "region",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Servers { command: ServersCommand::Label(ServerLabelArgs { remove, .. }) }
                if remove == ["region"]
        ));
    }

    #[test]
    fn it_should_read_a_metrics_range_of_a_week() {
        let cli = Cli::try_parse_from(["fundaia", "servers", "metrics", "madrid", "--range", "7d"])
            .unwrap();
        assert!(matches!(
            cli.command,
            Command::Servers { command: ServersCommand::Metrics { range, .. } } if range == "7d"
        ));
    }

    #[test]
    fn it_should_refuse_a_metrics_range_it_does_not_keep() {
        assert!(
            Cli::try_parse_from(["fundaia", "servers", "metrics", "madrid", "--range", "30d"])
                .is_err()
        );
    }
}
