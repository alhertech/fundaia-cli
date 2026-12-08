use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use super::shared::{euros, hint};
use crate::api::client::ApiClient;
use crate::api::models::email::{
    EmailOverview, EmailPlan, EmailSubscription, EmailTotals, OutboundSmtp,
};
use crate::commands::analytics::grouped;
use crate::commands::team::{address, counted, project_for};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

#[derive(Args)]
pub struct PlanArgs {
    /// El espacio: su id, slug o nombre. Sin él, el del proyecto.
    #[arg(long, value_name = "ESPACIO")]
    workspace: Option<String>,

    /// Imprime la dirección de la web donde se contrata un plan de Correo:
    /// allí se marcan las casillas del contrato y se paga en Stripe. Con
    /// suscripción, se gestiona en --portal.
    #[arg(long, conflicts_with_all = ["portal", "workspace"])]
    checkout: bool,

    /// Imprime la dirección del portal de Stripe de la suscripción, donde se
    /// gestiona (la tarjeta y la baja, según lo que permita la instancia).
    #[arg(long)]
    portal: bool,
}

#[derive(Args)]
pub struct WithdrawArgs {
    /// El espacio: su id, slug o nombre. Sin él, el del proyecto.
    #[arg(long, value_name = "ESPACIO")]
    workspace: Option<String>,

    /// El slug o el nombre del espacio, para mostrar que va en serio.
    #[arg(long, value_name = "ESPACIO")]
    confirm: Option<String>,
}

fn transport_lines(transport: &str, outbound: Option<&OutboundSmtp>) -> Vec<String> {
    match transport {
        "direct" => {
            let mut lines = vec![
                "Entrega directa: cada correo sale por SMTP hacia los servidores de quien lo recibe."
                    .to_owned(),
            ];
            if outbound.is_some_and(|outbound| outbound.port25 == "blocked") {
                lines.push(format!(
                    "{} los correos esperan en la cola y se reintentan durante 72 horas.",
                    "El puerto 25 de salida está cerrado:".style(theme::warning())
                ));
            }
            lines
        }
        "relay" => {
            vec!["Entrega por relé: cada correo sale por el relé SMTP de la instancia.".to_owned()]
        }
        _ => vec![
            format!(
                "{} nada sale de la plataforma.",
                "Modo de pruebas (sandbox):".style(theme::warning())
            ),
            "Los correos se aceptan, se guardan y se dan por entregados, pero no llegan a nadie."
                .to_owned(),
        ],
    }
}

fn totals_line(totals: &EmailTotals) -> String {
    [
        counted_long(totals.sent, "enviado", "enviados"),
        counted_long(totals.delivered, "entregado", "entregados"),
        counted_long(totals.bounced, "rebotado", "rebotados"),
        counted_long(totals.complained, "queja", "quejas"),
        counted_long(totals.opened, "abierto", "abiertos"),
        counted_long(totals.clicked, "clic", "clics"),
    ]
    .join(" · ")
}

fn counted_long(count: u64, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{} {many}", grouped(count))
    }
}

fn usage_line(subscription: &EmailSubscription) -> String {
    let usage = &subscription.usage;
    let allowance = subscription
        .allowance
        .as_ref()
        .filter(|_| subscription.governed);
    let of = |used: u64, cap: Option<u64>| match cap {
        Some(cap) => format!("{} de {}", grouped(used), grouped(cap)),
        None => grouped(used),
    };
    format!(
        "hoy {} · este mes {}",
        of(usage.today, allowance.and_then(|one| one.emails_per_day)),
        of(
            usage.this_month,
            allowance.and_then(|one| one.emails_per_month)
        ),
    )
}

fn setup_steps(overview: &EmailOverview) -> [(bool, &'static str, &'static str); 4] {
    let setup = &overview.setup;
    [
        (
            setup.domain_added,
            "Añade un dominio",
            "fundaia email domains add <dominio>",
        ),
        (
            setup.domain_verified,
            "Publica y verifica sus DNS",
            "fundaia email domains show <dominio>",
        ),
        (
            setup.key_created,
            "Crea una clave de API",
            "fundaia email keys create --name <nombre>",
        ),
        (
            setup.first_email_sent,
            "Envía el primer correo",
            "fundaia email send --from … --to … --subject …",
        ),
    ]
}

pub async fn show(client: &ApiClient, project: Option<&str>, format: Format) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client.email_overview(&project.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let overview = &answer.body;
    println!();
    println!(
        "  {}  {}",
        "Correo".style(theme::strong()),
        sanitise::plain(&project.name).style(theme::muted())
    );
    println!();
    for line in transport_lines(&overview.transport, overview.outbound.as_ref()) {
        println!("  {line}");
    }

    let steps = setup_steps(overview);
    if steps.iter().any(|(done, _, _)| !done) {
        println!();
        println!("  {}", "Para empezar".style(theme::strong()));
        for (done, step, command) in steps {
            if done {
                println!("    {} {step}", theme::CHECK.style(theme::success()));
            } else {
                println!(
                    "    {} {step:<28} {}",
                    theme::PENDING.style(theme::muted()),
                    command.style(theme::muted())
                );
            }
        }
    }

    println!();
    println!("  {}", "Últimos 30 días".style(theme::strong()));
    println!("    {}", totals_line(&overview.totals));
    println!();

    println!(
        "  {:<7} {}  {}",
        "API".style(theme::muted()),
        sanitise::plain(&overview.api_base_url),
        "(FUNDAIA_SEND_API_URL)".style(theme::muted())
    );
    match &overview.smtp {
        Some(smtp) => println!(
            "  {:<7} {}:{} · usuario fundaia · contraseña: una clave de API",
            "SMTP".style(theme::muted()),
            sanitise::plain(&smtp.host),
            smtp.port
        ),
        None => println!(
            "  {:<7} {}",
            "SMTP".style(theme::muted()),
            "no está abierto en esta instancia".style(theme::muted())
        ),
    }
    if overview.receiving {
        println!(
            "  {:<7} activa en los dominios que la piden (domains set --receiving on)",
            "Entrada".style(theme::muted())
        );
    }
    println!();
    println!(
        "  {}",
        [
            counted_long(overview.domains, "dominio", "dominios"),
            counted_long(overview.keys, "clave", "claves"),
            counted_long(overview.audiences, "audiencia", "audiencias"),
        ]
        .join(" · ")
        .style(theme::muted())
    );

    let subscription = &overview.subscription;
    if subscription.governed {
        let name = subscription
            .plan
            .as_ref()
            .map_or("Gratis", |plan| plan.name.as_str());
        println!(
            "  {} {} · {}",
            "Plan".style(theme::muted()),
            sanitise::plain(name).style(theme::strong()),
            usage_line(subscription)
        );
    }
    println!();
    Ok(())
}

fn per_unit(value: Option<u64>) -> String {
    value.map_or_else(|| "—".to_owned(), grouped)
}

const VAT_INCLUDED: &str = "Los precios llevan el IVA incluido.";

fn monthly_price(cents: u64) -> String {
    format!("{}/mes, IVA incluido", euros(cents))
}

fn plan_row(plan: &EmailPlan, current: Option<&str>) -> Vec<Cell> {
    let price = if plan.self_serve {
        format!("{}/mes", euros(plan.monthly_cents))
    } else {
        "a medida".to_owned()
    };
    let style = if current == Some(plan.key.as_str()) {
        theme::accent()
    } else {
        theme::strong()
    };
    vec![
        Cell::styled(plan.key.clone(), style),
        Cell::plain(price),
        Cell::plain(per_unit(plan.emails_per_month)),
        Cell::plain(per_unit(plan.emails_per_day)),
        Cell::plain(per_unit(plan.domains)),
        Cell::plain(format!("{} días", plan.retention_days)),
        Cell::styled(
            plan.overage_cents_per_thousand
                .map_or_else(|| "—".to_owned(), |cents| format!("{} / mil", euros(cents))),
            theme::muted(),
        ),
    ]
}

async fn workspace_of(
    client: &ApiClient,
    project: Option<&str>,
    workspace: Option<&str>,
) -> Result<(String, Option<String>)> {
    if let Some(reference) = workspace {
        return Ok((client.find_workspace(Some(reference)).await?.id, None));
    }
    let project = project_for(client, project).await?;
    let workspace_id = client
        .email_overview(&project.id)
        .await?
        .body
        .subscription
        .workspace_id;
    Ok((workspace_id, Some(project.id)))
}

fn checkout_refusal(subscription: &EmailSubscription) -> Option<&'static str> {
    if subscription.subscribed {
        return Some(
            "Este espacio ya tiene un plan de Correo: se gestiona con fundaia email plan --portal.",
        );
    }
    if !subscription.governed {
        return Some("Este espacio no tiene límites de Correo: no hay plan que contratar.");
    }
    if !subscription.selling || subscription.on_sale.is_empty() {
        return Some("Esta instancia todavía no vende planes de Correo.");
    }
    None
}

fn correo_page(project_id: &str) -> String {
    format!("/p/{project_id}/correo")
}

async fn checkout(client: &ApiClient, project: Option<&str>, format: Format) -> Result<()> {
    let project = project_for(client, project).await?;
    let subscription = client.email_overview(&project.id).await?.body.subscription;
    if let Some(refusal) = checkout_refusal(&subscription) {
        anyhow::bail!(refusal);
    }
    let url = address(client, &correo_page(&project.id));
    if format.answered_in_json(&serde_json::json!({ "url": url })) {
        return Ok(());
    }
    println!(
        "  {}",
        "Contrata en la web: marca las casillas del contrato y paga en Stripe."
            .style(theme::muted())
    );
    println!("  {}", sanitise::plain(&url));
    Ok(())
}

pub async fn plan(
    client: &ApiClient,
    project: Option<&str>,
    args: &PlanArgs,
    format: Format,
) -> Result<()> {
    if args.checkout {
        return checkout(client, project, format).await;
    }
    let (workspace_id, project_id) =
        workspace_of(client, project, args.workspace.as_deref()).await?;

    if args.portal {
        let answer = client
            .email_portal(&workspace_id, project_id.as_deref())
            .await?;
        if !format.answered_in_json(&answer.raw) {
            println!("  {}", sanitise::plain(&answer.body.url));
        }
        return Ok(());
    }

    let answer = client.email_subscription(&workspace_id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_subscription(&answer.body);
    Ok(())
}

fn withdrawal_refusal(name: &str, slug: &str, deadline_in: Option<&str>) -> String {
    match deadline_in {
        Some(deadline_in) => format!(
            "desistir cancela ahora mismo la suscripción de Correo de `{name}`, el espacio vuelve al plan Gratis de Correo y se te devuelve lo que pagaste o, si pediste que empezara ya, la cuota de los días que no hayas usado; el plazo acaba {deadline_in}: repite con --confirm {slug}"
        ),
        None => format!(
            "`{name}` no tiene un contrato de Correo del que pueda desistir: ya pasaron los 14 días, no hay suscripción de Correo, se contrató como empresa o ya desististe"
        ),
    }
}

pub async fn withdraw(
    client: &ApiClient,
    project: Option<&str>,
    args: &WithdrawArgs,
    format: Format,
) -> Result<()> {
    let (workspace_id, _) = workspace_of(client, project, args.workspace.as_deref()).await?;
    let workspace = client.find_workspace(Some(&workspace_id)).await?;
    let confirmation = args.confirm.as_deref();

    if confirmation != Some(workspace.slug.as_str())
        && confirmation != Some(workspace.name.as_str())
    {
        let status = client.email_withdrawal_status(&workspace.id).await?;
        let deadline_in = status.available_until.as_deref().map(time::until);
        return Err(Refused::invalid(withdrawal_refusal(
            &workspace.name,
            &workspace.slug,
            deadline_in.as_deref(),
        ))
        .into());
    }

    let withdrawal = client.email_withdraw(&workspace.id).await?;
    if format.answered_in_json(&withdrawal) {
        return Ok(());
    }

    println!(
        "  {} Has desistido del contrato de Correo de {}: suscripción cancelada y {} reembolsados.",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&workspace.name).style(theme::strong()),
        euros(withdrawal.refunded_cents),
    );
    hint(
        "El espacio vuelve al plan Gratis de Correo. Te hemos enviado la confirmación por correo.",
    );
    Ok(())
}

fn print_subscription(subscription: &EmailSubscription) {
    println!();
    if !subscription.governed {
        println!(
            "  {} {}",
            "Correo enviado:".style(theme::muted()),
            usage_line(subscription)
        );
        println!();
        return;
    }

    let current = subscription.plan.as_ref();
    let name = current.map_or("Gratis", |plan| plan.name.as_str());
    let mut heading = format!("Plan {}", sanitise::plain(name));
    if let Some(plan) = current.filter(|plan| plan.self_serve) {
        heading.push_str(&format!(" · {}", monthly_price(plan.monthly_cents)));
    }
    println!("  {}", heading.style(theme::strong()));
    println!("  {}", usage_line(subscription));
    if let Some(allowance) = &subscription.allowance {
        let domains = allowance.domains.map_or_else(
            || "dominios sin tope".to_owned(),
            |count| {
                counted(
                    u32::try_from(count).unwrap_or(u32::MAX),
                    "dominio",
                    "dominios",
                )
            },
        );
        println!(
            "  {}",
            format!(
                "{domains} · el contenido se guarda {} días",
                allowance.retention_days
            )
            .style(theme::muted())
        );
        if allowance.hard_stop {
            hint("Al llegar al tope, el envío se para hasta el día o el mes siguiente.");
        }
    }
    if subscription.overage > 0 {
        println!(
            "  {} {}",
            "Por encima del plan este mes:".style(theme::warning()),
            grouped(subscription.overage)
        );
    }
    if subscription.subscribed {
        let until = subscription
            .period_end
            .as_deref()
            .map(|end| format!(", renueva {}", time::until(end)))
            .unwrap_or_default();
        hint(&format!(
            "Suscripción {}{until}",
            sanitise::plain(subscription.stripe_status.as_deref().unwrap_or("activa"))
        ));
    }

    if !subscription.plans.is_empty() {
        println!();
        let mut table = Table::new(&[
            "plan", "precio", "al mes", "al día", "dominios", "guarda", "exceso",
        ]);
        for plan in &subscription.plans {
            table.push(plan_row(plan, current.map(|plan| plan.key.as_str())));
        }
        table.print();
        hint(VAT_INCLUDED);
    }
    println!();
    if let Some(next) = plan_hint(subscription) {
        hint(&next);
    }
}

fn plan_hint(subscription: &EmailSubscription) -> Option<String> {
    if subscription.subscribed {
        return Some("La suscripción se gestiona en: fundaia email plan --portal".to_owned());
    }
    checkout_refusal(subscription).is_none().then(|| {
        "Contrata en la web, con las casillas del contrato: fundaia email plan --checkout"
            .to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OVERVIEW: &str = r#"{
        "transport": "sandbox", "receiving": false, "smtp": null,
        "apiBaseUrl": "https://infrastructure.fundaia.com/api/email",
        "subscription": { "workspaceId": "wsp_1", "governed": false, "plan": null, "allowance": null,
            "usage": { "today": 3, "thisMonth": 1200, "monthStart": "2026-10-01T00:00:00.000Z" },
            "overage": 0, "subscribed": false, "stripeStatus": null, "periodEnd": null,
            "selling": false, "plans": [], "onSale": [] },
        "totals": { "sent": 1, "delivered": 12000, "bounced": 0, "complained": 0, "opened": 4, "clicked": 2 },
        "daily": [], "statusCounts": { "delivered": 12 },
        "setup": { "domainAdded": true, "domainVerified": false, "keyCreated": true, "firstEmailSent": false },
        "domains": 1, "keys": 1, "audiences": 0, "somethingNew": true
    }"#;

    fn overview() -> EmailOverview {
        serde_json::from_str(OVERVIEW).expect("the overview the server sends parses")
    }

    #[test]
    fn it_should_ask_for_the_workspace_slug_to_withdraw_from_correo() {
        assert!(withdrawal_refusal("Tienda", "tienda", Some("en 3 días"))
            .ends_with("repite con --confirm tienda"));
    }

    #[test]
    fn it_should_say_a_business_contract_has_no_correo_withdrawal() {
        assert!(withdrawal_refusal("Tienda", "tienda", None).contains("se contrató como empresa"));
    }

    #[test]
    fn it_should_say_nothing_leaves_in_the_sandbox() {
        let lines = theme::silenced(|| transport_lines("sandbox", None));
        assert!(lines[0].contains("nada sale de la plataforma"));
    }

    #[test]
    fn it_should_say_the_outbound_port_is_closed_for_direct_delivery() {
        let outbound = OutboundSmtp {
            port25: "blocked".to_owned(),
            checked_at: None,
        };
        let lines = theme::silenced(|| transport_lines("direct", Some(&outbound)));
        assert!(lines[1].contains("puerto 25 de salida está cerrado"));
    }

    #[test]
    fn it_should_count_the_last_thirty_days_in_spanish() {
        assert_eq!(
            totals_line(&overview().totals),
            "1 enviado · 12.000 entregados · 0 rebotados · 0 quejas · 4 abiertos · 2 clics"
        );
    }

    #[test]
    fn it_should_leave_the_limits_out_of_an_ungoverned_workspace() {
        assert_eq!(
            usage_line(&overview().subscription),
            "hoy 3 · este mes 1200"
        );
    }

    #[test]
    fn it_should_count_usage_against_the_allowance_of_a_governed_workspace() {
        let mut subscription = overview().subscription;
        subscription.governed = true;
        subscription.allowance = Some(crate::api::models::email::EmailAllowance {
            emails_per_month: Some(3_000),
            emails_per_day: Some(100),
            ..Default::default()
        });
        assert_eq!(
            usage_line(&subscription),
            "hoy 3 de 100 · este mes 1200 de 3000"
        );
    }

    fn on_sale() -> EmailSubscription {
        let mut subscription = overview().subscription;
        subscription.governed = true;
        subscription.selling = true;
        subscription.on_sale = vec!["pro".to_owned(), "escala".to_owned()];
        subscription
    }

    #[test]
    fn it_should_offer_checkout_to_a_workspace_without_a_subscription() {
        assert!(plan_hint(&on_sale()).is_some_and(|hint| hint.ends_with("--checkout")));
    }

    #[test]
    fn it_should_send_the_checkout_to_the_web_where_the_contract_is_accepted() {
        assert_eq!(correo_page("prj_1"), "/p/prj_1/correo");
    }

    #[test]
    fn it_should_let_a_workspace_without_a_subscription_buy_a_plan() {
        assert_eq!(checkout_refusal(&on_sale()), None);
    }

    #[test]
    fn it_should_refuse_a_checkout_to_a_workspace_already_subscribed() {
        let mut subscription = on_sale();
        subscription.subscribed = true;
        assert!(
            checkout_refusal(&subscription).is_some_and(|refusal| refusal.ends_with("--portal."))
        );
    }

    #[test]
    fn it_should_refuse_a_checkout_while_the_instance_sells_no_plan() {
        let mut subscription = on_sale();
        subscription.on_sale = Vec::new();
        assert_eq!(
            checkout_refusal(&subscription),
            Some("Esta instancia todavía no vende planes de Correo.")
        );
    }

    #[test]
    fn it_should_refuse_a_checkout_to_an_ungoverned_workspace() {
        let mut subscription = on_sale();
        subscription.governed = false;
        assert!(checkout_refusal(&subscription)
            .is_some_and(|refusal| refusal.contains("no tiene límites")));
    }

    #[test]
    fn it_should_send_a_subscribed_workspace_to_the_portal_to_change_plan() {
        let mut subscription = overview().subscription;
        subscription.selling = true;
        subscription.subscribed = true;
        subscription.on_sale = vec!["pro".to_owned()];
        assert!(plan_hint(&subscription).is_some_and(|hint| hint.ends_with("--portal")));
    }

    #[test]
    fn it_should_say_a_plans_monthly_price_includes_vat() {
        assert_eq!(monthly_price(1_500), "15 €/mes, IVA incluido");
    }

    #[test]
    fn it_should_point_at_the_next_setup_step_left() {
        let pending: Vec<&str> = setup_steps(&overview())
            .iter()
            .filter(|(done, _, _)| !done)
            .map(|(_, step, _)| *step)
            .collect();
        assert_eq!(
            pending,
            ["Publica y verifica sus DNS", "Envía el primer correo"]
        );
    }
}
