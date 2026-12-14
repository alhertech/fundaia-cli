use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use super::shared::{euros, hint};
use crate::api::client::ApiClient;
use crate::api::models::email::{
    EmailAllowance, EmailOverview, EmailSubscription, EmailTotals, OutboundSmtp,
};
use crate::commands::analytics::grouped;
use crate::commands::team::project_for;
use crate::exit::Refused;
use crate::output::Format;
use crate::render::{sanitise, theme, time};

#[derive(Args)]
pub struct PlanArgs {
    /// El espacio, por su id, slug o nombre. Sin él, el del proyecto.
    #[arg(long, value_name = "ESPACIO")]
    workspace: Option<String>,

    /// Imprime la dirección del portal de Stripe de una suscripción de Correo
    /// contratada aparte antes de que Correo entrara en los planes, donde se
    /// gestiona (la tarjeta y la baja, según lo que permita la instancia).
    #[arg(long)]
    portal: bool,
}

#[derive(Args)]
pub struct WithdrawArgs {
    /// El espacio, por su id, slug o nombre. Sin él, el del proyecto.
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
                "Entrega directa. Cada correo sale por SMTP hacia los servidores de quien lo recibe."
                    .to_owned(),
            ];
            if outbound.is_some_and(|outbound| outbound.port25 == "blocked") {
                lines.push(format!(
                    "{} así que los correos esperan en la cola y se reintentan durante 72 horas.",
                    "El puerto 25 de salida está cerrado,".style(theme::warning())
                ));
            }
            lines
        }
        "relay" => {
            vec!["Entrega por relé. Cada correo sale por el relé SMTP de la instancia.".to_owned()]
        }
        _ => vec![
            format!(
                "{} Nada sale de la plataforma.",
                "Modo de pruebas (sandbox).".style(theme::warning())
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
    .join(", ")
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
        "hoy {}, este mes {}",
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
            "  {:<7} {}:{}, con el usuario fundaia y una clave de API como contraseña",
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
        .join(", ")
        .style(theme::muted())
    );

    let subscription = &overview.subscription;
    if subscription.governed {
        println!(
            "  {}, {}",
            plan_heading(subscription).style(theme::strong()),
            usage_line(subscription)
        );
    }
    println!();
    Ok(())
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

pub async fn plan(
    client: &ApiClient,
    project: Option<&str>,
    args: &PlanArgs,
    format: Format,
) -> Result<()> {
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
            "desistir cancela ahora mismo la suscripción de Correo de `{name}`, Correo sigue con lo que incluya el plan de Fundaia del espacio y se te devuelve lo que pagaste o, si pediste que empezara ya, la cuota de los días que no hayas usado; el plazo acaba {deadline_in}. Repite con --confirm {slug}"
        ),
        None => format!(
            "`{name}` no tiene un contrato de Correo del que pueda desistir, porque ya pasaron los 14 días, no hay suscripción de Correo, se contrató como empresa o ya desististe"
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
        "  {} Has desistido del contrato de Correo de {}. La suscripción está cancelada y se han reembolsado {}.",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&workspace.name).style(theme::strong()),
        euros(withdrawal.refunded_cents),
    );
    hint(
        "Correo sigue con lo que incluya el plan de Fundaia del espacio. Te hemos enviado la confirmación por correo.",
    );
    Ok(())
}

fn count(value: u64) -> String {
    grouped(value)
}

fn plan_heading(subscription: &EmailSubscription) -> String {
    if subscription.source.as_deref() == Some("separate") {
        let name = subscription
            .plan
            .as_ref()
            .map_or("Correo", |plan| plan.name.as_str());
        return format!("Correo {}", sanitise::plain(name));
    }
    subscription.platform_plan.as_ref().map_or_else(
        || "Sin plan de Fundaia".to_owned(),
        |plan| format!("Plan {}", sanitise::plain(&plan.name)),
    )
}

fn terms_lines(subscription: &EmailSubscription) -> Vec<String> {
    let Some(allowance) = subscription.allowance.as_ref() else {
        return Vec::new();
    };
    if subscription.source.as_deref() == Some("kept") {
        return kept_free_lines(allowance);
    }
    if subscription.source.as_deref() != Some("plan") {
        return Vec::new();
    }
    if allowance.real_recipients == Some(false) {
        return vec![
            "Sin un plan de Fundaia, Correo solo escribe a las personas de tu espacio, a la dirección verificada de su cuenta, y a las direcciones de prueba (las que acaban en @prueba.fundaia.com).".to_owned(),
            format!(
                "Hasta {} correos al mes y {} al día, desde un dominio verificado.",
                count(allowance.emails_per_month.unwrap_or(0)),
                count(allowance.emails_per_day.unwrap_or(0))
            ),
            "Al llegar a un límite, el envío se para hasta el día o el mes siguiente.".to_owned(),
        ];
    }
    let whose = match subscription.platform_plan.as_ref() {
        Some(plan) if plan.key == "custom" => "Tu plan a medida".to_owned(),
        Some(plan) => format!("Tu plan {}", sanitise::plain(&plan.name)),
        None => "Tu plan".to_owned(),
    };
    let domains = match allowance.domains.unwrap_or(0) {
        1 => "un dominio".to_owned(),
        many => format!("{} dominios", count(many)),
    };
    let mut lines = vec![format!(
        "{whose} incluye {} correos al mes y {domains}.",
        count(allowance.emails_per_month.unwrap_or(0))
    )];
    if let Some(per_day) = allowance.emails_per_day {
        lines.push(format!("Hasta {} al día.", count(per_day)));
    }
    lines.push(
        "Al llegar a un límite, el envío se para hasta el día o el periodo siguiente.".to_owned(),
    );
    let keeps_broadcasts =
        subscription.tier.as_deref() == Some("hobby") && allowance.broadcasts == Some(true);
    if keeps_broadcasts {
        lines.push("Este espacio conserva las difusiones que tenía antes de que Correo fuera incluido en los planes, mientras siga en este plan.".to_owned());
    }
    lines
}

fn kept_free_lines(allowance: &EmailAllowance) -> Vec<String> {
    vec![
        format!(
            "Este espacio conserva el Correo que tenía antes de que fuera incluido en los planes, con {} correos al mes, {} al día y un dominio.",
            count(allowance.emails_per_month.unwrap_or(0)),
            count(allowance.emails_per_day.unwrap_or(0))
        ),
        "Lo conserva mientras no tenga un plan. Si contrata uno y después se da de baja o deja de pagar, solo podrá escribir a las personas del espacio y a las direcciones de prueba.".to_owned(),
    ]
}

fn print_subscription(subscription: &EmailSubscription) {
    println!();
    if !subscription.governed {
        println!(
            "  {} {}",
            "Enviados".style(theme::muted()),
            usage_line(subscription)
        );
        println!();
        return;
    }

    println!("  {}", plan_heading(subscription).style(theme::strong()));
    println!("  {}", usage_line(subscription));
    if let Some(notice) = subscription.stop_notice.as_deref() {
        println!("  {}", sanitise::plain(notice).style(theme::danger()));
    }
    for line in terms_lines(subscription) {
        println!("  {}", line.style(theme::muted()));
    }
    if subscription.overage > 0 {
        println!(
            "  {}",
            format!(
                "{} por encima de lo incluido en este periodo",
                counted_long(subscription.overage, "correo", "correos")
            )
            .style(theme::warning())
        );
    }
    if subscription.subscribed {
        let until = subscription
            .period_end
            .as_deref()
            .map(|end| format!(", renueva {}", time::until(end)))
            .unwrap_or_default();
        hint(&format!(
            "Suscripción de Correo {}{until}",
            sanitise::plain(subscription.stripe_status.as_deref().unwrap_or("activa"))
        ));
    }
    println!();
    if let Some(next) = plan_hint(subscription) {
        hint(next);
    }
}

fn plan_hint(subscription: &EmailSubscription) -> Option<&'static str> {
    if subscription.subscribed {
        return Some("La suscripción de Correo se gestiona con fundaia email plan --portal");
    }
    if subscription.source.as_deref() == Some("kept") {
        return Some("Para enviar más, elige Hobby o Pro en Facturación (fundaia plans)");
    }
    if subscription.source.as_deref() != Some("plan") {
        return None;
    }
    match subscription.tier.as_deref() {
        Some("none") => Some("Para escribir a cualquier dirección, elige Hobby o Pro en Facturación (fundaia plans)"),
        Some("hobby")
            if subscription
                .allowance
                .as_ref()
                .is_some_and(|allowance| allowance.broadcasts == Some(true)) =>
        {
            Some("Para enviar más y usar más dominios, pasa a Pro en Facturación (fundaia plans)")
        }
        Some("hobby") => Some("Para enviar más, usar más dominios y mandar difusiones, pasa a Pro en Facturación (fundaia plans)"),
        _ => None,
    }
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
            .ends_with("Repite con --confirm tienda"));
    }

    #[test]
    fn it_should_say_a_business_contract_has_no_correo_withdrawal() {
        assert!(withdrawal_refusal("Tienda", "tienda", None).contains("se contrató como empresa"));
    }

    #[test]
    fn it_should_say_nothing_leaves_in_the_sandbox() {
        let lines = theme::silenced(|| transport_lines("sandbox", None));
        assert!(lines[0].contains("Nada sale de la plataforma"));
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
            "1 enviado, 12.000 entregados, 0 rebotados, 0 quejas, 4 abiertos, 2 clics"
        );
    }

    #[test]
    fn it_should_leave_the_limits_out_of_an_ungoverned_workspace() {
        assert_eq!(usage_line(&overview().subscription), "hoy 3, este mes 1200");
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
            "hoy 3 de 100, este mes 1200 de 3000"
        );
    }

    fn on_plan(tier: &str, key: &str, name: &str) -> EmailSubscription {
        let mut subscription = overview().subscription;
        subscription.governed = true;
        subscription.source = Some("plan".to_owned());
        subscription.tier = Some(tier.to_owned());
        subscription.platform_plan = Some(crate::api::models::email::PlatformPlan {
            key: key.to_owned(),
            name: name.to_owned(),
        });
        subscription
    }

    fn pro() -> EmailSubscription {
        let mut subscription = on_plan("pro", "pro", "Pro");
        subscription.allowance = Some(crate::api::models::email::EmailAllowance {
            emails_per_month: Some(10_000),
            emails_per_day: Some(1_000),
            domains: Some(10),
            monthly_ceiling: Some(10_000),
            real_recipients: Some(true),
            ..Default::default()
        });
        subscription
    }

    #[test]
    fn it_should_name_the_platform_plan_correo_comes_from() {
        assert_eq!(plan_heading(&pro()), "Plan Pro");
    }

    #[test]
    fn it_should_say_a_workspace_has_no_platform_plan() {
        let mut subscription = on_plan("none", "", "");
        subscription.platform_plan = None;
        assert_eq!(plan_heading(&subscription), "Sin plan de Fundaia");
    }

    #[test]
    fn it_should_say_what_pro_includes_and_that_it_stops_at_its_limits() {
        assert_eq!(
            terms_lines(&pro()),
            [
                "Tu plan Pro incluye 10.000 correos al mes y 10 dominios.",
                "Hasta 1000 al día.",
                "Al llegar a un límite, el envío se para hasta el día o el periodo siguiente."
            ]
        );
    }

    #[test]
    fn it_should_say_a_workspace_without_a_plan_reaches_its_members_and_the_test_addresses() {
        let mut subscription = on_plan("none", "", "");
        subscription.allowance = Some(crate::api::models::email::EmailAllowance {
            real_recipients: Some(false),
            emails_per_month: Some(100),
            emails_per_day: Some(20),
            ..Default::default()
        });
        assert_eq!(
            terms_lines(&subscription),
            vec![
                "Sin un plan de Fundaia, Correo solo escribe a las personas de tu espacio, a la dirección verificada de su cuenta, y a las direcciones de prueba (las que acaban en @prueba.fundaia.com).",
                "Hasta 100 correos al mes y 20 al día, desde un dominio verificado.",
                "Al llegar a un límite, el envío se para hasta el día o el mes siguiente."
            ]
        );
    }

    #[test]
    fn it_should_send_a_hobby_workspace_to_pro_for_more() {
        assert!(plan_hint(&on_plan("hobby", "hobby", "Hobby"))
            .is_some_and(|hint| hint.contains("pasa a Pro")));
    }

    #[test]
    fn it_should_offer_nothing_more_to_a_pro_workspace() {
        assert_eq!(plan_hint(&pro()), None);
    }

    #[test]
    fn it_should_send_a_separate_correo_subscription_to_the_portal() {
        let mut subscription = overview().subscription;
        subscription.subscribed = true;
        assert!(plan_hint(&subscription).is_some_and(|hint| hint.ends_with("--portal")));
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

    fn kept_free() -> EmailSubscription {
        let mut subscription = overview().subscription;
        subscription.governed = true;
        subscription.source = Some("kept".to_owned());
        subscription.allowance = Some(crate::api::models::email::EmailAllowance {
            emails_per_month: Some(3_000),
            emails_per_day: Some(100),
            domains: Some(1),
            real_recipients: Some(true),
            ..Default::default()
        });
        subscription
    }

    #[test]
    fn it_should_head_the_kept_correo_as_no_platform_plan() {
        assert_eq!(plan_heading(&kept_free()), "Sin plan de Fundaia");
    }

    #[test]
    fn it_should_say_what_the_kept_free_plan_includes() {
        assert_eq!(
            terms_lines(&kept_free()).first().map(String::as_str),
            Some("Este espacio conserva el Correo que tenía antes de que fuera incluido en los planes, con 3000 correos al mes, 100 al día y un dominio.")
        );
    }

    #[test]
    fn it_should_point_the_kept_free_plan_to_the_platform_plans() {
        assert_eq!(
            plan_hint(&kept_free()),
            Some("Para enviar más, elige Hobby o Pro en Facturación (fundaia plans)")
        );
    }

    #[test]
    fn it_should_say_in_two_sentences_until_when_the_kept_correo_lasts() {
        assert_eq!(
            terms_lines(&kept_free()),
            vec![
                "Este espacio conserva el Correo que tenía antes de que fuera incluido en los planes, con 3000 correos al mes, 100 al día y un dominio.".to_owned(),
                "Lo conserva mientras no tenga un plan. Si contrata uno y después se da de baja o deja de pagar, solo podrá escribir a las personas del espacio y a las direcciones de prueba.".to_owned(),
            ]
        );
    }

    #[test]
    fn it_should_read_the_stop_notice_the_server_sends() {
        let subscription: EmailSubscription = serde_json::from_str(
            r#"{ "governed": true, "stopNotice": "Has llegado al límite de hoy. Puedes seguir enviando a la 01:00 (hora de Madrid)." }"#,
        )
        .expect("a subscription with a stop notice parses");
        assert_eq!(
            subscription.stop_notice.as_deref(),
            Some(
                "Has llegado al límite de hoy. Puedes seguir enviando a la 01:00 (hora de Madrid)."
            )
        );
    }
}
