use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{Member, WorkspaceClosure};
use crate::exit::Refused;
use crate::output::{self, Format};
use crate::render::number;
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;
use crate::render::time;

fn role_label(role: &str) -> &str {
    match role {
        "admin" => "administrador",
        _ => "miembro",
    }
}

fn status_label(status: &str) -> &str {
    match status {
        "pending" => "pendiente",
        "accepted" => "aceptada",
        _ => "caducada",
    }
}

pub async fn list(client: &ApiClient, format: Format) -> Result<()> {
    let workspaces = client.workspaces().await?;

    if format.answered_in_json(&workspaces) {
        return Ok(());
    }

    let mut table = Table::new(&["id", "espacio", "slug", "tu papel", "cierre"]);

    for workspace in &workspaces {
        table.push(vec![
            Cell::styled(workspace.id.clone(), theme::muted()),
            Cell::styled(workspace.name.clone(), theme::strong()),
            Cell::plain(workspace.slug.clone()),
            Cell::plain(
                workspace
                    .role
                    .as_deref()
                    .map(role_label)
                    .unwrap_or("")
                    .to_string(),
            ),
            match &workspace.closure {
                Some(closure) => Cell::styled(closure_cell(closure), theme::warning()),
                None => Cell::styled("", theme::muted()),
            },
        ]);
    }

    table.print_or("Todavía no hay ningún espacio.");
    Ok(())
}

fn format_euros(micros: i64) -> String {
    let euros = micros as f64 / 1e6;
    if micros == 0 {
        return "0 €".to_string();
    }
    if euros.abs() < 0.01 {
        return format!("{} €", number::decimal(euros, 4));
    }

    format!("{} €", number::decimal(euros, 2))
}

fn euros_of_cents(cents: u64) -> String {
    format!("{},{:02} €", cents / 100, cents % 100)
}

pub async fn withdraw(
    client: &ApiClient,
    reference: Option<&str>,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;

    if confirmation != Some(workspace.slug.as_str())
        && confirmation != Some(workspace.name.as_str())
    {
        let status = client.withdrawal_status(&workspace.id).await?;
        let refusal = match status.available_until {
            Some(until) => format!(
                "desistir cancela ahora mismo la suscripción de `{}` y te devuelve la cuota de los días que no hayas usado. El plazo acaba {}. Para desistir, repite con --confirm {}",
                workspace.name,
                time::until(&until),
                workspace.slug,
            ),
            None => format!(
                "`{}` no tiene un contrato del que pueda desistir, porque ya pasaron los 14 días, no hay suscripción en vigor o ya desististe",
                workspace.name,
            ),
        };
        return Err(Refused::invalid(refusal).into());
    }

    let withdrawal = client.withdraw(&workspace.id).await?;
    if format.answered_in_json(&withdrawal) {
        return Ok(());
    }

    println!(
        "  {} Has desistido del contrato de {}, con la suscripción cancelada y {} reembolsados.",
        theme::CHECK.style(theme::success()),
        workspace.name.style(theme::strong()),
        euros_of_cents(withdrawal.refunded_cents),
    );
    println!(
        "  {}",
        "Te hemos enviado la confirmación por correo.".style(theme::muted()),
    );
    Ok(())
}

pub async fn credits(client: &ApiClient, reference: Option<&str>, format: Format) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    let credits = client.credits(&workspace.id).await?;

    if format.answered_in_json(&credits) {
        return Ok(());
    }

    println!();
    println!("  {}", workspace.name.style(theme::strong()));
    println!();
    println!(
        "  {} {}",
        "saldo   ".style(theme::muted()),
        format_euros(credits.balance_micros).style(theme::strong()),
    );
    println!(
        "  {} {}",
        "recargado".style(theme::muted()),
        format_euros(credits.added_micros),
    );
    println!(
        "  {} {}",
        "gastado ".style(theme::muted()),
        format_euros(credits.spent_micros),
    );

    if !credits.may_run_agent {
        println!();
        println!(
            "  {}",
            "Sin saldo, así que los agentes de este espacio están parados.".style(theme::warning()),
        );
    } else if credits.running_low {
        println!();
        println!(
            "  {}",
            format!(
                "Queda el {} % del crédito.",
                credits.remaining_percent.unwrap_or(0)
            )
            .style(theme::warning()),
        );
    }

    if credits.history.is_empty() {
        println!();
        return Ok(());
    }

    println!();
    let mut table = Table::new(&["cuándo", "concepto", "importe"]);
    for entry in &credits.history {
        let amount = format!(
            "{}{}",
            if entry.amount_micros >= 0 { "+" } else { "−" },
            format_euros(entry.amount_micros.abs())
        );

        table.push(vec![
            Cell::styled(
                time::relative_time(&entry.created_at).unwrap_or_else(|| entry.created_at.clone()),
                theme::muted(),
            ),
            Cell::plain(entry.detail.clone()),
            Cell::styled(amount, theme::strong()),
        ]);
    }
    table.print();

    Ok(())
}

fn phase_label(phase: &str) -> &str {
    match phase {
        "exporting" => "exportando (descarga lo que necesites)",
        "purging" => "borrando",
        "retained" => "solo facturación",
        "forgotten" => "olvidado",
        _ => phase,
    }
}

fn reason_label(reason: &str) -> &str {
    match reason {
        "subscription-ended" => "la suscripción terminó",
        "last-member-left" => "el último miembro borró su cuenta",
        "closed-by-admin" => "lo cerró un administrador",
        _ => reason,
    }
}

fn closure_cell(closure: &WorkspaceClosure) -> String {
    match closure.phase.as_str() {
        "exporting" => format!("borra el {}", time::calendar_day(&closure.purge_at)),
        "purging" => "borrando".to_owned(),
        _ => format!(
            "solo facturación hasta el {}",
            time::calendar_day(&closure.forget_at)
        ),
    }
}

fn print_closure(name: &str, closure: Option<&WorkspaceClosure>) {
    let name = sanitise::plain(name);
    let Some(closure) = closure else {
        println!(
            "  {} {} está abierto.",
            theme::CHECK.style(theme::success()),
            name.style(theme::strong())
        );
        return;
    };

    println!();
    println!("  {} se está cerrando", name.style(theme::strong()));
    println!();
    println!(
        "  {} {}",
        "fase      ".style(theme::muted()),
        phase_label(&closure.phase).style(theme::warning())
    );
    println!(
        "  {} {}",
        "motivo    ".style(theme::muted()),
        reason_label(&closure.reason)
    );
    println!(
        "  {} {}",
        "cerrado   ".style(theme::muted()),
        time::calendar_day(&closure.closed_at)
    );
    println!(
        "  {} {}",
        "se borra  ".style(theme::muted()),
        time::calendar_day(&closure.purge_at).style(theme::strong())
    );
    println!(
        "  {} se guarda hasta el {}",
        "facturación".style(theme::muted()),
        time::calendar_day(&closure.forget_at)
    );

    if closure.phase == "exporting" {
        println!();
        println!(
            "  {}",
            "Descarga sus copias con `fundaia backups export <proyecto>` y `fundaia backups download <id>`, y su manifiesto con `fundaia export <proyecto>`."
                .style(theme::muted())
        );
        if closure.reopenable {
            println!(
                "  {}",
                "Un administrador puede deshacerlo con `fundaia workspace reopen`."
                    .style(theme::muted())
            );
        }
    }
    println!();
}

pub async fn closure(client: &ApiClient, reference: Option<&str>, format: Format) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    let answer = client.workspace_closure(&workspace.id).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_closure(&workspace.name, answer.body.closure.as_ref());
    Ok(())
}

pub async fn close(
    client: &ApiClient,
    reference: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let workspace = client.find_workspace(Some(reference)).await?;

    let Some(confirmation) = confirmation
        .filter(|typed| *typed == workspace.name.as_str() || *typed == workspace.slug.as_str())
    else {
        return Err(Refused::invalid(format!(
            "cerrar `{}` para sus servicios y, en 30 días, borra sus proyectos, sus volúmenes y sus copias. Repite el nombre con --confirm {}. Su plan se da de baja, no se renueva al acabar el mes ya pagado y no se devuelve lo que queda de él. Si lo reabres antes de que acabe ese mes, el plan sigue; después, contrata un plan en Facturación para reabrirlo.",
            workspace.name, workspace.slug,
        ))
        .into());
    };

    let answer = client.close_workspace(&workspace.id, confirmation).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_closure(&workspace.name, answer.body.closure.as_ref());
    Ok(())
}

pub async fn reopen(client: &ApiClient, reference: &str, format: Format) -> Result<()> {
    let workspace = client.find_workspace(Some(reference)).await?;
    client.reopen_workspace(&workspace.id).await?;

    if format.answered_in_json(&serde_json::json!({ "reopened": workspace.id })) {
        return Ok(());
    }
    println!(
        "  {} {} vuelve a estar abierto.",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&workspace.name).style(theme::strong())
    );
    Ok(())
}

pub async fn require_second_factor(
    client: &ApiClient,
    reference: Option<&str>,
    required: bool,
    format: Format,
) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    let answer = client
        .require_second_factor(&workspace.id, required)
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let name = answer
        .body
        .workspace
        .name
        .style(theme::strong())
        .to_string();
    if answer.body.workspace.require_second_factor {
        println!(
            "  {} {name} exige doble factor, así que quien no tenga passkey ni código de verificación no entra en sus proyectos.",
            theme::CHECK.style(theme::success())
        );
    } else {
        println!(
            "  {} {name} ya no exige doble factor.",
            theme::CHECK.style(theme::success())
        );
    }
    Ok(())
}

/// What one row of `workspace members` says. A deleted account keeps its row, so the history of who
/// was there still reads right, but shows only the name the server gives it («Cuenta eliminada»):
/// its GitHub, address, role and last visit are no longer anybody's, as on the web.
struct MemberLine {
    name: String,
    github: String,
    email: String,
    role: String,
    seen: String,
}

impl MemberLine {
    fn of(member: &Member) -> Self {
        let name = member
            .display_name
            .clone()
            .unwrap_or_else(|| member.user_id.clone());
        let none = String::new;
        if member.account_deleted {
            return Self {
                name,
                github: none(),
                email: none(),
                role: none(),
                seen: none(),
            };
        }
        Self {
            name,
            github: member
                .github_login
                .as_ref()
                .map(|login| format!("@{login}"))
                .unwrap_or_else(none),
            email: member.email.clone().unwrap_or_else(none),
            role: role_label(&member.role).to_string(),
            seen: member
                .last_seen_at
                .as_deref()
                .and_then(time::relative_time)
                .unwrap_or_else(none),
        }
    }
}

pub async fn members(client: &ApiClient, reference: Option<&str>, format: Format) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    let (members, invitations) = tokio::join!(
        client.members(&workspace.id),
        client.invitations(&workspace.id)
    );

    if format.is_json() {
        output::emit(&serde_json::json!({
            "workspace": workspace,
            "members": members?,
            "invitations": invitations?,
        }));
        return Ok(());
    }

    println!();
    println!("  {}", workspace.name.style(theme::strong()));
    println!();

    let mut table = Table::new(&["usuario", "github", "correo", "papel", "2fa", "visto"]);

    for member in &members? {
        let shown = MemberLine::of(member);
        table.push(vec![
            Cell::styled(shown.name, theme::strong()),
            Cell::plain(shown.github),
            Cell::plain(shown.email),
            Cell::plain(shown.role),
            match member.second_factor {
                Some(true) => Cell::styled("sí", theme::success()),
                Some(false) => Cell::styled(
                    "no",
                    if workspace.require_second_factor {
                        theme::danger()
                    } else {
                        theme::muted()
                    },
                ),
                None => Cell::styled("", theme::muted()),
            },
            Cell::styled(shown.seen, theme::muted()),
        ]);
    }

    table.print();

    let pending: Vec<_> = invitations?
        .into_iter()
        .filter(|invitation| invitation.status == "pending")
        .collect();

    if pending.is_empty() {
        return Ok(());
    }

    println!();
    println!("  {}", "Invitaciones pendientes".style(theme::muted()));
    println!();

    let mut invitations = Table::new(&["id", "correo", "papel", "estado"]);
    for invitation in &pending {
        invitations.push(vec![
            Cell::styled(invitation.id.clone(), theme::muted()),
            Cell::styled(invitation.email.clone(), theme::strong()),
            Cell::plain(role_label(&invitation.role).to_string()),
            Cell::plain(status_label(&invitation.status).to_string()),
        ]);
    }
    invitations.print();

    Ok(())
}

pub async fn invite(
    client: &ApiClient,
    reference: Option<&str>,
    email: &str,
    admin: bool,
    format: Format,
) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    let role = if admin { "admin" } else { "member" };

    let answer = client.invite(&workspace.id, email, role).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let sent = &answer.body;

    println!();
    println!(
        "  {} Invitación enviada a {} como {}",
        theme::CHECK.style(theme::success()),
        email.style(theme::strong()),
        role_label(role),
    );
    println!("    {}", sent.accept_url.style(theme::muted()));
    println!();

    Ok(())
}

pub async fn revoke(
    client: &ApiClient,
    reference: Option<&str>,
    invitation_id: &str,
    format: Format,
) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    client
        .revoke_invitation(&workspace.id, invitation_id)
        .await?;
    if format.is_json() {
        return Ok(());
    }

    println!(
        "  {} Invitación retirada",
        theme::CHECK.style(theme::success())
    );
    Ok(())
}

pub async fn remove(
    client: &ApiClient,
    reference: Option<&str>,
    user_id: &str,
    format: Format,
) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    client.remove_member(&workspace.id, user_id).await?;
    if format.is_json() {
        return Ok(());
    }

    println!(
        "  {} {user_id} ya no está en {}",
        theme::CHECK.style(theme::success()),
        workspace.name.style(theme::strong()),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{euros_of_cents, MemberLine};
    use crate::api::models::Member;

    fn member(json: serde_json::Value) -> Member {
        serde_json::from_value(json).expect("a member as the server sends it")
    }

    #[test]
    fn it_should_show_only_the_name_of_a_deleted_account() {
        let shown = MemberLine::of(&member(serde_json::json!({
            "userId": "u_1",
            "role": "admin",
            "displayName": "Cuenta eliminada",
            "githubLogin": "ana",
            "email": "ana@example.com",
            "lastSeenAt": "2026-12-01T10:00:00.000Z",
            "accountDeleted": true,
        })));
        assert_eq!(shown.name, "Cuenta eliminada");
        assert_eq!(
            [shown.github, shown.email, shown.role, shown.seen],
            ["", "", "", ""]
        );
    }

    #[test]
    fn it_should_show_a_member_from_a_platform_that_does_not_say_whether_the_account_is_deleted() {
        let shown = MemberLine::of(&member(serde_json::json!({
            "userId": "u_2",
            "role": "member",
            "displayName": "Ana",
            "githubLogin": "ana",
            "email": "ana@example.com",
        })));
        assert_eq!(shown.name, "Ana");
        assert_eq!(shown.github, "@ana");
        assert_eq!(shown.email, "ana@example.com");
        assert_ne!(shown.role, "");
    }

    #[test]
    fn it_should_say_in_json_whether_the_account_is_deleted() {
        let json = serde_json::to_value(member(serde_json::json!({
            "userId": "u_1",
            "role": "member",
            "accountDeleted": true,
        })))
        .expect("serialises");
        assert_eq!(json["accountDeleted"], true);
    }

    #[test]
    fn it_should_write_a_refund_with_its_cents() {
        assert_eq!(euros_of_cents(1_560), "15,60 €");
    }

    #[test]
    fn it_should_write_a_refund_under_a_euro_with_a_leading_zero() {
        assert_eq!(euros_of_cents(5), "0,05 €");
    }
}
