use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::output::Format;

#[derive(Args)]
pub struct RulesArgs {
    pub project: String,
    pub service: String,

    /// An address to try against the saved rules, for example
    /// `https://tienda.com/blog/x` or a path such as `/api/pedidos`.
    #[arg(long = "try", value_name = "URL")]
    pub trial: Option<String>,

    /// The method of the request to try, GET by default.
    #[arg(long, requires = "trial")]
    pub method: Option<String>,

    /// The Origin a browser would send with it.
    #[arg(long, requires = "trial")]
    pub origin: Option<String>,
}

#[derive(Subcommand)]
pub enum RedirectCommand {
    /// The redirects of a service.
    List { project: String, service: String },

    /// Add one, or replace the one from the same host or path.
    Add {
        project: String,
        service: String,
        /// One of the service's hostnames, or a path such as `/old` or `/blog/*`.
        from: String,
        /// A host for a host redirect; a path or an `https://` address, with
        /// `:splat` where the star's match goes, for a path one.
        to: String,
        /// 301, 302, 307 or 308.
        #[arg(long, default_value_t = 301)]
        status: u16,
    },

    /// Remove the one from this host or path.
    Rm {
        project: String,
        service: String,
        from: String,
    },
}

#[derive(Subcommand)]
pub enum HeaderCommand {
    /// The headers the gateway adds.
    List { project: String, service: String },

    /// Add one, or change the one with the same name.
    Set {
        project: String,
        service: String,
        name: String,
        value: String,
        /// Replace the service's own value too; without it, only when the
        /// answer lacks the header.
        #[arg(long = "override")]
        replaces: bool,
    },

    /// Remove one by name.
    Rm {
        project: String,
        service: String,
        name: String,
    },

    /// Add HSTS, X-Content-Type-Options, Referrer-Policy, X-Frame-Options and
    /// frame-ancestors where they are missing.
    Security { project: String, service: String },
}

#[derive(Args)]
pub struct CorsArgs {
    pub project: String,
    pub service: String,

    /// An origin that may call, such as `https://tienda.com`,
    /// `https://*.tienda.com` for its subdomains, or `*`. Repeat it for
    /// several.
    #[arg(
        long = "origin",
        required_unless_present = "off",
        conflicts_with = "off"
    )]
    pub origins: Vec<String>,

    /// A method allowed; GET, HEAD, POST, PUT, PATCH and DELETE when omitted.
    #[arg(long = "method", conflicts_with = "off")]
    pub methods: Vec<String>,

    /// A request header allowed; Content-Type and Authorization when omitted,
    /// `*` for whatever the browser asks.
    #[arg(long = "header", conflicts_with = "off")]
    pub headers: Vec<String>,

    /// A response header the browser may read.
    #[arg(long = "expose", conflicts_with = "off")]
    pub expose: Vec<String>,

    /// Allow cookies and Authorization; then `*` is not an origin.
    #[arg(long, conflicts_with = "off")]
    pub credentials: bool,

    /// Seconds a browser keeps the preflight answer, 0 to 86400.
    #[arg(long, conflicts_with = "off")]
    pub max_age: Option<u32>,

    /// Remove CORS, so the answers carry whatever the service says.
    #[arg(long)]
    pub off: bool,
}

#[derive(Subcommand)]
pub enum RouteCommand {
    /// The path routes of a service, and whether each can be followed.
    List { project: String, service: String },

    /// Send a prefix to another public service of the same environment.
    Add {
        project: String,
        service: String,
        /// `/api`, `/api/v2`.
        prefix: String,
        /// The service that answers it, by name, slug or id.
        target: String,
        /// Send `/api/x` as `/x`; the service reads the prefix from
        /// `X-Forwarded-Prefix`.
        #[arg(long)]
        strip: bool,
    },

    /// Remove the route of this prefix.
    Rm {
        project: String,
        service: String,
        prefix: String,
    },
}

#[derive(Args)]
pub struct ErrorPageArgs {
    pub project: String,
    pub service: String,

    /// 502, 503, 504 or waiting.
    pub page: String,

    /// The HTML file, or `-` to read it from the input.
    pub file: Option<String>,

    /// Back to the platform's page.
    #[arg(long, conflicts_with = "file")]
    pub default: bool,

    /// Turn the waiting page off; for 502, 503 or 504, the same as --default.
    #[arg(long, conflicts_with_all = ["file", "default"])]
    pub off: bool,
}

pub async fn redirects(client: &ApiClient, command: RedirectCommand, format: Format) -> Result<()> {
    match command {
        RedirectCommand::List { project, service } => {
            let change = super::RedirectChange::List;
            super::redirects(client, &project, &service, change, format).await
        }
        RedirectCommand::Add {
            project,
            service,
            from,
            to,
            status,
        } => {
            let change = super::RedirectChange::Add {
                from: &from,
                to: &to,
                status,
            };
            super::redirects(client, &project, &service, change, format).await
        }
        RedirectCommand::Rm {
            project,
            service,
            from,
        } => {
            let change = super::RedirectChange::Remove { from: &from };
            super::redirects(client, &project, &service, change, format).await
        }
    }
}

pub async fn headers(client: &ApiClient, command: HeaderCommand, format: Format) -> Result<()> {
    match command {
        HeaderCommand::List { project, service } => {
            let change = super::HeaderChange::List;
            super::headers(client, &project, &service, change, format).await
        }
        HeaderCommand::Set {
            project,
            service,
            name,
            value,
            replaces,
        } => {
            let change = super::HeaderChange::Set {
                name: &name,
                value: &value,
                replaces,
            };
            super::headers(client, &project, &service, change, format).await
        }
        HeaderCommand::Rm {
            project,
            service,
            name,
        } => {
            let change = super::HeaderChange::Remove { name: &name };
            super::headers(client, &project, &service, change, format).await
        }
        HeaderCommand::Security { project, service } => {
            let change = super::HeaderChange::Security;
            super::headers(client, &project, &service, change, format).await
        }
    }
}

pub async fn routes(client: &ApiClient, command: RouteCommand, format: Format) -> Result<()> {
    match command {
        RouteCommand::List { project, service } => {
            let change = super::RouteChange::List;
            super::routes(client, &project, &service, change, format).await
        }
        RouteCommand::Add {
            project,
            service,
            prefix,
            target,
            strip,
        } => {
            let change = super::RouteChange::Add {
                prefix: &prefix,
                target: &target,
                strip,
            };
            super::routes(client, &project, &service, change, format).await
        }
        RouteCommand::Rm {
            project,
            service,
            prefix,
        } => {
            let change = super::RouteChange::Remove { prefix: &prefix };
            super::routes(client, &project, &service, change, format).await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_read_the_status_of_a_redirect() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "redirects",
            "add",
            "tienda",
            "web",
            "/blog/*",
            "https://blog.tienda.com/:splat",
            "--status",
            "308",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Redirects {
                command: RedirectCommand::Add { status: 308, .. }
            }
        ));
    }

    #[test]
    fn it_should_ask_cors_for_an_origin_unless_it_is_turned_off() {
        assert!(Cli::try_parse_from(["fundaia", "cors", "tienda", "api"]).is_err());
    }

    #[test]
    fn it_should_not_take_an_origin_and_off_together() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "cors",
            "tienda",
            "api",
            "--origin",
            "https://tienda.com",
            "--off"
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_a_route_that_strips_its_prefix() {
        let cli = Cli::try_parse_from([
            "fundaia", "routes", "add", "tienda", "web", "/api", "api", "--strip",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Routes {
                command: RouteCommand::Add { strip: true, .. }
            }
        ));
    }

    #[test]
    fn it_should_try_an_address_against_the_rules() {
        let cli =
            Cli::try_parse_from(["fundaia", "rules", "tienda", "web", "--try", "/viejo"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Rules(RulesArgs { trial: Some(url), .. }) if url == "/viejo"
        ));
    }
}
