use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::output::Format;

mod details;
mod invoices;
mod ledger;
mod words;

#[derive(Args)]
pub struct BillingArgs {
    #[command(subcommand)]
    command: BillingCommand,
}

#[derive(Subcommand)]
enum BillingCommand {
    /// Las facturas de un espacio, con su número, fecha, total, trato fiscal y si
    /// está vigente, sustituida o es una rectificativa.
    #[command(alias = "facturas")]
    Invoices(invoices::InvoicesArgs),

    /// Una factura del espacio, por el id que da `invoices`.
    #[command(alias = "factura")]
    Invoice {
        #[command(subcommand)]
        command: invoices::InvoiceCommand,
    },

    /// Los datos de facturación del espacio, es decir, a nombre de quién salen sus
    /// facturas.
    ///
    /// `set` los cambia para las próximas; con `--replace`, también sustituye
    /// facturas ya emitidas. Solo administradores.
    #[command(alias = "datos", args_conflicts_with_subcommands = true)]
    Details(details::DetailsArgs),

    /// El registro de facturas de un año o un trimestre, con los totales por trato
    /// fiscal, IVA, comisiones de Stripe y la entrega pendiente. Solo para
    /// quien administra la instancia.
    ///
    /// `--publish` vuelve a publicar en Drive el registro del año entero.
    #[command(alias = "registro")]
    Ledger(ledger::LedgerArgs),
}

#[derive(Args)]
struct WorkspaceChoice {
    /// El espacio, por su id, slug o nombre. Sin él, el primero.
    #[arg(long, value_name = "ESPACIO")]
    workspace: Option<String>,
}

pub async fn run(client: &ApiClient, args: BillingArgs, format: Format) -> Result<()> {
    match args.command {
        BillingCommand::Invoices(args) => invoices::list(client, args, format).await,
        BillingCommand::Invoice { command } => invoices::run(client, command, format).await,
        BillingCommand::Details(args) => details::run(client, args, format).await,
        BillingCommand::Ledger(args) => ledger::run(client, args, format).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Harness {
        #[command(subcommand)]
        command: BillingCommand,
    }

    fn parsed(arguments: &[&str]) -> Result<BillingCommand, clap::Error> {
        Harness::try_parse_from(std::iter::once("billing").chain(arguments.iter().copied()))
            .map(|harness| harness.command)
    }

    #[test]
    fn it_should_read_the_invoices_by_their_spanish_name() {
        assert!(matches!(
            parsed(&["facturas"]),
            Ok(BillingCommand::Invoices(_))
        ));
    }

    #[test]
    fn it_should_read_the_details_by_their_spanish_name() {
        assert!(matches!(parsed(&["datos"]), Ok(BillingCommand::Details(_))));
    }

    #[test]
    fn it_should_read_the_ledger_by_its_spanish_name() {
        assert!(matches!(
            parsed(&["registro", "--year", "2026"]),
            Ok(BillingCommand::Ledger(_))
        ));
    }

    #[test]
    fn it_should_refuse_billing_without_a_subcommand() {
        assert!(parsed(&[]).is_err());
    }
}
