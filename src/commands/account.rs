use anyhow::Result;
use clap::Subcommand;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{AccountDeletionPreview, AccountWorkspace, NotificationAddress};
use crate::output::Format;
use crate::render::{sanitise, theme};

#[derive(Subcommand)]
pub enum AccountCommand {
    /// What deleting your account would do, and where to do it.
    ///
    /// It deletes nothing, because an account is only deleted from the browser,
    /// with a fresh passkey or code and its login typed back, never with a
    /// token. This says whether it can be (an instance owner cannot; the only
    /// admin of a shared space must name another first), which spaces close
    /// with it and which ones you leave.
    Delete,

    /// Where the platform's notices reach you (alerts, the weekly digest and
    /// the warnings before a space closes).
    ///
    /// With no subcommand it says which address they go to. That is your
    /// account's email, which comes from GitHub, unless you set another one
    /// here. How you sign in does not change.
    Notices {
        #[command(subcommand)]
        command: Option<NoticesCommand>,
    },
}

#[derive(Subcommand)]
pub enum NoticesCommand {
    /// Send every notice to this address instead of your account's email.
    Set {
        #[arg(value_name = "EMAIL")]
        address: String,
    },

    /// Send notices back to your account's email.
    Clear,
}

pub async fn run(client: &ApiClient, command: AccountCommand, format: Format) -> Result<()> {
    match command {
        AccountCommand::Delete => delete(client, format).await,
        AccountCommand::Notices { command } => match command {
            None => notices(client, format).await,
            Some(NoticesCommand::Set { address }) => set_notices(client, &address, format).await,
            Some(NoticesCommand::Clear) => clear_notices(client, format).await,
        },
    }
}

fn names(workspaces: &[AccountWorkspace]) -> String {
    workspaces
        .iter()
        .map(|workspace| format!("\"{}\"", sanitise::plain(&workspace.name)))
        .collect::<Vec<_>>()
        .join(", ")
}

pub async fn delete(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.account_deletion().await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_preview(&answer.body, client.base());
    Ok(())
}

fn print_preview(preview: &AccountDeletionPreview, base: &str) {
    println!();
    if let Some(refusal) = &preview.refusal {
        println!(
            "  {} {}",
            "No se puede borrar.".style(theme::danger()),
            sanitise::plain(refusal)
        );
        println!();
        return;
    }

    println!("  {}", "Borrar tu cuenta.".style(theme::strong()));
    println!(
        "  {} cierra todas tus sesiones y tus tokens y retira el acceso a GitHub",
        theme::ARROW.style(theme::muted())
    );
    println!(
        "  {} lo que escribiste en el foro y en los chats queda firmado como \"Cuenta eliminada\"",
        theme::ARROW.style(theme::muted())
    );
    if !preview.closing.is_empty() {
        println!(
            "  {} cierra {}, así que sus servicios se paran y en 30 días se borran con sus copias",
            theme::ARROW.style(theme::muted()),
            names(&preview.closing).style(theme::warning())
        );
    }
    if !preview.leaving.is_empty() {
        println!(
            "  {} sales de {}",
            theme::ARROW.style(theme::muted()),
            names(&preview.leaving)
        );
    }
    println!();
    println!(
        "  {}",
        format!(
            "Se hace desde el navegador, nunca con un token. Abre {base}, menú de la cuenta > Cuenta > Borrar cuenta, y escribe {}.",
            sanitise::plain(&preview.confirmation)
        )
        .style(theme::muted())
    );
    if preview.reassertion_needed {
        println!(
            "  {}",
            "Te pedirá tu passkey o tu código de verificación antes de borrarla."
                .style(theme::muted())
        );
    }
    println!();
}

pub async fn notices(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.notification_address().await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!("  {}", where_notices_go(&answer.body));
    Ok(())
}

pub async fn set_notices(client: &ApiClient, address: &str, format: Format) -> Result<()> {
    let answer = client.set_notification_address(Some(address)).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} {}",
        theme::CHECK.style(theme::success()),
        where_notices_go(&answer.body)
    );
    Ok(())
}

pub async fn clear_notices(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.set_notification_address(None).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} {}",
        theme::CHECK.style(theme::success()),
        where_cleared_notices_go(&answer.body)
    );
    Ok(())
}

fn where_notices_go(notices: &NotificationAddress) -> String {
    let Some(effective) = notices.effective.as_deref() else {
        return "Los avisos no llegan a ningún correo porque tu cuenta no tiene uno y no has puesto otro para avisos.".to_owned();
    };
    let shown = sanitise::plain(effective);
    match (&notices.address, notices.account_email.as_deref()) {
        (None, _) => format!("Los avisos van a {shown}, el correo de tu cuenta."),
        (Some(_), Some(account)) if account != effective => format!(
            "Los avisos van a {shown}, no al correo de tu cuenta ({}).",
            sanitise::plain(account)
        ),
        (Some(_), _) => format!("Los avisos van a {shown}, el correo que pusiste para avisos."),
    }
}

fn where_cleared_notices_go(notices: &NotificationAddress) -> String {
    match notices.effective.as_deref() {
        Some(effective) => format!(
            "Los avisos vuelven al correo de tu cuenta, {}.",
            sanitise::plain(effective)
        ),
        None => "Los avisos vuelven al correo de tu cuenta, pero tu cuenta no tiene uno, así que no llegarán a ningún correo.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_name_the_workspaces_between_quotes() {
        let workspaces = vec![
            AccountWorkspace {
                name: "Mi espacio".to_owned(),
            },
            AccountWorkspace {
                name: "Equipo".to_owned(),
            },
        ];
        assert_eq!(names(&workspaces), "\"Mi espacio\", \"Equipo\"");
    }

    fn notices(address: Option<&str>, account_email: Option<&str>) -> NotificationAddress {
        NotificationAddress {
            address: address.map(str::to_owned),
            account_email: account_email.map(str::to_owned),
            effective: address.or(account_email).map(str::to_owned),
        }
    }

    #[test]
    fn it_should_say_notices_go_to_the_account_email_when_no_address_is_set() {
        assert_eq!(
            where_notices_go(&notices(None, Some("ana@cuenta.example.test"))),
            "Los avisos van a ana@cuenta.example.test, el correo de tu cuenta."
        );
    }

    #[test]
    fn it_should_name_the_account_email_when_the_notice_address_differs() {
        assert_eq!(
            where_notices_go(&notices(
                Some("avisos@equipo.example.test"),
                Some("ana@cuenta.example.test")
            )),
            "Los avisos van a avisos@equipo.example.test, no al correo de tu cuenta (ana@cuenta.example.test)."
        );
    }

    #[test]
    fn it_should_call_the_address_chosen_when_the_account_has_no_email() {
        assert_eq!(
            where_notices_go(&notices(Some("avisos@equipo.example.test"), None)),
            "Los avisos van a avisos@equipo.example.test, el correo que pusiste para avisos."
        );
    }

    #[test]
    fn it_should_call_the_address_chosen_when_it_matches_the_account_email() {
        assert_eq!(
            where_notices_go(&notices(
                Some("ana@cuenta.example.test"),
                Some("ana@cuenta.example.test")
            )),
            "Los avisos van a ana@cuenta.example.test, el correo que pusiste para avisos."
        );
    }

    #[test]
    fn it_should_say_notices_reach_no_email_when_there_is_none() {
        assert_eq!(
            where_notices_go(&notices(None, None)),
            "Los avisos no llegan a ningún correo porque tu cuenta no tiene uno y no has puesto otro para avisos."
        );
    }

    #[test]
    fn it_should_strip_escapes_from_the_address_the_server_sent() {
        assert!(
            !where_notices_go(&notices(Some("\u{1b}[2Javisos@equipo.example.test"), None))
                .contains('\u{1b}')
        );
    }

    #[test]
    fn it_should_name_the_account_email_cleared_notices_return_to() {
        assert_eq!(
            where_cleared_notices_go(&notices(None, Some("ana@cuenta.example.test"))),
            "Los avisos vuelven al correo de tu cuenta, ana@cuenta.example.test."
        );
    }

    #[test]
    fn it_should_warn_that_cleared_notices_reach_no_email_without_an_account_email() {
        assert_eq!(
            where_cleared_notices_go(&notices(None, None)),
            "Los avisos vuelven al correo de tu cuenta, pero tu cuenta no tiene uno, así que no llegarán a ningún correo."
        );
    }
}
