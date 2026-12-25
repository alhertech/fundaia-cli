use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::output::Format;

mod broadcasts;
mod contacts;
mod domains;
mod keys;
mod messages;
mod overview;
mod received;
mod shared;
mod suppressions;
mod templates;
mod webhooks;

#[derive(Args)]
pub struct EmailArgs {
    #[command(subcommand)]
    command: Option<EmailCommand>,

    /// El proyecto, por su id, slug o nombre. Sin él, el único que ves.
    #[arg(long, global = true, value_name = "PROYECTO")]
    project: Option<String>,
}

#[derive(Subcommand)]
enum EmailCommand {
    /// Envía un correo desde un dominio verificado, ya o a una hora, y dice su
    /// id y su estado.
    Send(messages::SendArgs),

    /// Los correos enviados, el último primero.
    List(messages::ListArgs),

    /// Un correo con sus destinatarios y su estado, la historia de eventos y su texto.
    Show(messages::ShowArgs),

    /// Descarga un adjunto de un correo enviado, en la salida estándar o en un
    /// archivo.
    Attachment(messages::AttachmentArgs),

    /// Cancela un correo programado o en cola que aún no ha salido.
    Cancel {
        /// El correo, por su id.
        #[arg(value_name = "CORREO")]
        email: String,
    },

    /// Cambia la hora de un correo programado.
    Reschedule {
        /// El correo, por su id.
        #[arg(value_name = "CORREO")]
        email: String,

        /// Cuándo, hasta 30 días, como 2026-11-03T09:00:00Z o "in 2 hours".
        #[arg(long, value_name = "CUÁNDO")]
        at: String,
    },

    /// Los dominios desde los que se envía, con sus registros DNS, verificación,
    /// seguimiento, TLS y recepción.
    Domains(domains::DomainsArgs),

    /// Las claves de la API fundaia-send (fdm_…).
    Keys(keys::KeysArgs),

    /// Da a un servicio una clave de solo envío en FUNDAIA_SEND_API_KEY y
    /// FUNDAIA_SEND_API_URL (y SMTP_*, si la instancia lo abre). Con --env, en ese
    /// entorno.
    Connect {
        /// El servicio, por su id, slug o nombre.
        #[arg(value_name = "SERVICIO")]
        service: String,
    },

    /// Las audiencias, que son listas de contactos a las que van las difusiones.
    Audiences(contacts::AudiencesArgs),

    /// Los contactos de una audiencia. Sin subcomando, la lista.
    Contacts(contacts::ContactsArgs),

    /// Difusiones, es decir, un correo a todos los suscritos de una audiencia.
    Broadcasts(broadcasts::BroadcastsArgs),

    /// Plantillas con {{variables}}, en borrador y publicadas.
    Templates(templates::TemplatesArgs),

    /// Webhooks de eventos del correo (entregado, rebotado, abierto…), firmados
    /// con su secreto.
    Webhooks(webhooks::WebhooksArgs),

    /// El correo que llega a los dominios con recepción.
    Received(received::ReceivedArgs),

    /// Las direcciones a las que no se envía.
    Suppressions(suppressions::SuppressionsArgs),

    /// Las últimas llamadas a la API de correo del proyecto, con su ruta, estado y
    /// clave.
    Requests(suppressions::RequestsArgs),

    /// Lo que incluye Correo en el plan del espacio y lo gastado en el
    /// periodo; --portal da el portal de Stripe de una suscripción de Correo
    /// contratada aparte antes.
    Plan(overview::PlanArgs),

    /// Desiste de un contrato de Correo contratado aparte en los 14 días
    /// siguientes a contratarlo (derecho de desistimiento, solo como
    /// particular). La suscripción se cancela en el momento, Correo sigue con
    /// lo que incluya el plan del espacio y se te devuelve lo pagado o, si
    /// pediste que empezara ya, los días que no hayas usado.
    #[command(alias = "desistir")]
    Withdraw(overview::WithdrawArgs),
}

pub async fn run(client: &ApiClient, args: EmailArgs, format: Format) -> Result<()> {
    let project = args.project.as_deref();
    match args.command {
        None => overview::show(client, project, format).await,
        Some(EmailCommand::Send(send)) => messages::send(client, project, &send, format).await,
        Some(EmailCommand::List(list)) => messages::list(client, project, &list, format).await,
        Some(EmailCommand::Show(show)) => messages::show(client, project, &show, format).await,
        Some(EmailCommand::Attachment(attachment)) => {
            messages::attachment(client, project, &attachment, format).await
        }
        Some(EmailCommand::Cancel { email }) => {
            messages::cancel(client, project, &email, format).await
        }
        Some(EmailCommand::Reschedule { email, at }) => {
            messages::reschedule(client, project, &email, &at, format).await
        }
        Some(EmailCommand::Domains(domains)) => {
            domains::run(client, project, domains, format).await
        }
        Some(EmailCommand::Keys(keys)) => keys::run(client, project, keys, format).await,
        Some(EmailCommand::Connect { service }) => {
            keys::connect(client, project, &service, format).await
        }
        Some(EmailCommand::Audiences(audiences)) => {
            contacts::audiences(client, project, audiences, format).await
        }
        Some(EmailCommand::Contacts(contacts)) => {
            contacts::contacts(client, project, contacts, format).await
        }
        Some(EmailCommand::Broadcasts(broadcasts)) => {
            broadcasts::run(client, project, broadcasts, format).await
        }
        Some(EmailCommand::Templates(templates)) => {
            templates::run(client, project, templates, format).await
        }
        Some(EmailCommand::Webhooks(webhooks)) => {
            webhooks::run(client, project, webhooks, format).await
        }
        Some(EmailCommand::Received(received)) => {
            received::run(client, project, received, format).await
        }
        Some(EmailCommand::Suppressions(suppressions)) => {
            suppressions::run(client, project, suppressions, format).await
        }
        Some(EmailCommand::Requests(requests)) => {
            suppressions::requests(client, project, &requests, format).await
        }
        Some(EmailCommand::Plan(plan)) => overview::plan(client, project, &plan, format).await,
        Some(EmailCommand::Withdraw(withdraw)) => {
            overview::withdraw(client, project, &withdraw, format).await
        }
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::cli::{Cli, Command};

    fn email(arguments: &[&str]) -> EmailArgs {
        let cli = Cli::try_parse_from(["fundaia", "email"].iter().chain(arguments))
            .expect("the arguments parse");
        match cli.command {
            Command::Email(args) => args,
            _ => unreachable!("the command is email"),
        }
    }

    #[test]
    fn it_should_show_the_overview_without_a_subcommand() {
        assert!(email(&["--project", "tienda"]).command.is_none());
    }

    #[test]
    fn it_should_take_the_project_after_the_subcommand() {
        assert_eq!(
            email(&["domains", "list", "--project", "tienda"])
                .project
                .as_deref(),
            Some("tienda")
        );
    }

    #[test]
    fn it_should_read_the_audience_before_the_contacts_subcommand() {
        assert!(matches!(
            email(&["contacts", "Clientes", "add", "ana@example.org"]).command,
            Some(EmailCommand::Contacts(_))
        ));
    }

    #[test]
    fn it_should_read_a_reschedule_in_words() {
        assert!(matches!(
            email(&["reschedule", "eml_1", "--at", "in 2 hours"]).command,
            Some(EmailCommand::Reschedule { at, .. }) if at == "in 2 hours"
        ));
    }

    #[test]
    fn it_should_read_an_attachment_to_download_by_its_name() {
        assert!(matches!(
            email(&[
                "attachment",
                "eml_1",
                "factura.pdf",
                "--output",
                "factura.pdf"
            ])
            .command,
            Some(EmailCommand::Attachment(_))
        ));
    }

    #[test]
    fn it_should_refuse_an_attachment_download_without_the_attachment() {
        assert!(Cli::try_parse_from(["fundaia", "email", "attachment", "eml_1"]).is_err());
    }

    #[test]
    fn it_should_read_a_received_attachment_to_download() {
        assert!(matches!(
            email(&["received", "attachment", "emr_1", "0", "-o", "foto.png"]).command,
            Some(EmailCommand::Received(_))
        ));
    }

    #[test]
    fn it_should_read_a_correo_withdrawal_in_spanish() {
        assert!(matches!(
            email(&["desistir", "--confirm", "tienda"]).command,
            Some(EmailCommand::Withdraw(_))
        ));
    }

    #[test]
    fn it_should_refuse_a_send_without_anyone_to_send_it_to() {
        assert!(Cli::try_parse_from(["fundaia", "email", "send", "--subject", "Hola"]).is_err());
    }

    #[test]
    fn it_should_refuse_a_tracking_switch_that_is_not_on_or_off() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "email",
            "domains",
            "set",
            "tienda.com",
            "--open-tracking",
            "yes"
        ])
        .is_err());
    }

    #[test]
    fn it_should_refuse_a_status_the_platform_does_not_have() {
        assert!(Cli::try_parse_from(["fundaia", "email", "list", "--status", "lost"]).is_err());
    }

    #[test]
    fn it_should_connect_in_the_environment_the_global_flag_names() {
        let cli = Cli::try_parse_from(["fundaia", "email", "connect", "api", "--env", "staging"])
            .expect("the arguments parse");
        assert_eq!(cli.environment.as_deref(), Some("staging"));
    }
}
