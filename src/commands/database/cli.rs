use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::commands::flags::ProtectedFlag;
use crate::output::Format;

#[derive(Subcommand)]
pub enum DatabaseCommand {
    /// La versión de PostgreSQL de una base y las nuevas que hay, con lo que
    /// tardaría cada una y cuánto esperan las consultas en el cambio.
    ///
    /// Como mucho una menor (misma mayor, imagen nueva) y una mayor (la última).
    /// Avisa si la copia de los datos no cabe en el disco del servidor. Una base
    /// sin pooler delante no se actualiza. En ese caso lo dice y da el comando
    /// que lo pone.
    Updates {
        project: String,
        service: String,

        /// Mira ahora en Docker Hub y en la base, en vez de usar la comprobación diaria.
        #[arg(long)]
        check: bool,
    },

    /// Actualiza la base y espera, enseñando cada fase con lo que lleva y lo
    /// que queda.
    ///
    /// Sin `--minor` ni `--major` va la mayor si la hay y, si no, la menor; al día,
    /// sale 0 sin hacer nada. Si la actualización falla, lo hecho se deshace y
    /// sale con 11. Sin pooler delante, sale con 4.
    Upgrade(DatabaseUpgradeArgs),

    /// Pone el pooler delante de una base que aún no lo tiene, y espera como
    /// `upgrade`.
    ///
    /// Las apps conectadas se redesplegarán una vez, sin cortar peticiones, y
    /// desde entonces leen `DATABASE_URL` (por el pooler) y `DIRECT_DATABASE_URL`
    /// (sesión, para migraciones y LISTEN).
    Pooler {
        project: String,
        service: String,

        /// Vuelve en cuanto empieza, sin esperar a que acabe.
        #[arg(long)]
        detach: bool,

        #[command(flatten)]
        protected: ProtectedFlag,
    },

    /// Una actualización, por el id que dan `upgrade` y `updates`, con sus fases
    /// y hasta cuándo se puede volver atrás.
    Show { upgrade_id: String },

    /// Vuelve a la mayor anterior, dentro de los 7 días siguientes a la
    /// actualización, sin perder lo escrito desde entonces.
    Rollback {
        /// El id de la actualización mayor que se deshace.
        upgrade_id: String,

        #[command(flatten)]
        protected: ProtectedFlag,
    },
}

#[derive(Args)]
pub struct DatabaseUpgradeArgs {
    pub project: String,
    pub service: String,

    /// La menor, con la misma mayor y una imagen nueva. Las consultas esperan unos segundos
    /// en el pooler.
    #[arg(long, conflicts_with_all = ["major", "to"])]
    pub minor: bool,

    /// La mayor nueva, que arranca al lado, copia los datos mientras la base sigue
    /// funcionando y cambia con las consultas en pausa. Las conexiones de
    /// sesión (`DIRECT_DATABASE_URL`) sí se cortan en el cambio.
    #[arg(long)]
    pub major: bool,

    /// La mayor a la que ir, como comprobación; implica `--major`.
    #[arg(long, value_name = "MAYOR")]
    pub to: Option<u32>,

    /// Vuelve en cuanto empieza, sin esperar a que acabe.
    #[arg(long)]
    pub detach: bool,

    #[command(flatten)]
    pub protected: ProtectedFlag,
}

pub async fn run(client: &ApiClient, command: DatabaseCommand, format: Format) -> Result<()> {
    match command {
        DatabaseCommand::Updates {
            project,
            service,
            check,
        } => super::updates(client, &project, &service, check, format).await,
        DatabaseCommand::Upgrade(arguments) => {
            let request = super::UpgradeRequest {
                project: &arguments.project,
                service: &arguments.service,
                wanted: super::Wanted::from_flags(arguments.minor, arguments.major, arguments.to),
                detach: arguments.detach,
            };
            super::upgrade(&arguments.protected.applied_to(client), request, format).await
        }
        DatabaseCommand::Pooler {
            project,
            service,
            detach,
            protected,
        } => {
            super::pooler(
                &protected.applied_to(client),
                &project,
                &service,
                detach,
                format,
            )
            .await
        }
        DatabaseCommand::Show { upgrade_id } => super::show(client, &upgrade_id, format).await,
        DatabaseCommand::Rollback {
            upgrade_id,
            protected,
        } => super::rollback(&protected.applied_to(client), &upgrade_id, format).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_refuse_asking_for_the_minor_and_the_major_at_once() {
        assert!(Cli::try_parse_from([
            "fundaia", "database", "upgrade", "tienda", "postgres", "--minor", "--major",
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_the_environment_typed_back_on_a_database_rollback() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "database",
            "rollback",
            "dbu_x",
            "--confirm",
            "production",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Database {
                command: DatabaseCommand::Rollback { protected: ProtectedFlag { confirm: Some(name) }, .. }
            } if name == "production"
        ));
    }
}
