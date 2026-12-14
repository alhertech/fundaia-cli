use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;

use super::{cents_words, limits_words, Cents};
use crate::api::client::ApiClient;
use crate::api::models::billing::{CustomPlan, CustomPlanFields, CustomPlanStatus};
use crate::exit::{classify, Exit, Refused};
use crate::output::{self, Format};
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;
use crate::render::time;

const WORKSPACE_ID_PREFIX: &str = "wsp_";

const MEGABYTES_PER_GIGABYTE: u64 = 1024;

#[derive(Subcommand)]
pub enum CustomPlanCommand {
    /// Los planes a medida de la instancia, con su espacio, su cuota, el uso
    /// que incluye, sus límites, cuándo caduca la oferta y si está ofrecido,
    /// caducado, contratado o archivado. Debajo, el enlace de pago de cada uno
    /// ofrecido.
    List,

    /// Prepara un plan a medida para el espacio de un cliente.
    ///
    /// Aparece solo en Facturación de ese espacio, como una opción más con su
    /// botón de pago, y trae un enlace de pago que se puede mandar a quien no
    /// tiene cuenta. La oferta dura 7 días. Después caduca y deja de poder
    /// pagarse hasta que `renew` la vuelva a ofrecer. Si el espacio ya tenía
    /// otro ofrecido sin contratar, ese se archiva. Un límite que no pases
    /// queda sin límite.
    Create(CreateArgs),

    /// Cambia un plan a medida. Solo se toca lo que pases.
    ///
    /// Cambiar uno sin contratar lo vuelve a ofrecer 7 días desde ahora. Una
    /// vez contratado, su cuota y su uso incluido ya no cambian (para otro
    /// precio, crea otro plan y ofrécelo); sus límites, sí.
    Update(UpdateArgs),

    /// Vuelve a ofrecer un plan a medida 7 días más, desde ahora.
    ///
    /// Vale para uno ofrecido o ya caducado, y el enlace de pago sigue siendo
    /// el mismo. Si el espacio tenía otro plan ofrecido, ese se archiva. Uno
    /// archivado o contratado no se puede renovar.
    Renew {
        /// El plan, por el id que da `list` (cpl_…).
        #[arg(value_name = "PLAN")]
        id: String,
    },

    /// Archiva un plan a medida, que deja de ofrecerse. No se puede archivar uno
    /// que alguien tiene contratado.
    Archive {
        /// El plan, por el id que da `list` (cpl_…).
        #[arg(value_name = "PLAN")]
        id: String,
    },
}

#[derive(Args)]
pub struct CreateArgs {
    /// El espacio del cliente, por su id (wsp_…), slug o nombre.
    #[arg(value_name = "ESPACIO")]
    workspace: String,

    /// El nombre del plan, como lo verá el cliente.
    #[arg(long, value_name = "NOMBRE")]
    name: String,

    /// La cuota al mes, en euros con el IVA incluido, como `45`, `45,50` o `45.50`.
    #[arg(long, value_name = "EUROS")]
    monthly: Cents,

    /// El uso que incluye la cuota, en euros, como `45`, `45,50` o `45.50`. Lo que
    /// pase de ahí se cobra por lo que se usa.
    #[arg(long, value_name = "EUROS")]
    included: Cents,

    #[command(flatten)]
    limits: LimitArgs,
}

#[derive(Args)]
pub struct UpdateArgs {
    /// El plan, por el id que da `list` (cpl_…).
    #[arg(value_name = "PLAN")]
    id: String,

    /// El nombre del plan, como lo verá el cliente.
    #[arg(long, value_name = "NOMBRE")]
    name: Option<String>,

    /// La cuota al mes, en euros con el IVA incluido, como `45`, `45,50` o `45.50`.
    #[arg(long, value_name = "EUROS")]
    monthly: Option<Cents>,

    /// El uso que incluye la cuota, en euros, como `45`, `45,50` o `45.50`.
    #[arg(long, value_name = "EUROS")]
    included: Option<Cents>,

    #[command(flatten)]
    limits: LimitArgs,
}

#[derive(Args)]
pub struct LimitArgs {
    /// La memoria máxima de cada servicio, en MB (`4096` son 4 GB).
    #[arg(long = "memory-mb", value_name = "MB", value_parser = clap::value_parser!(u64).range(1..))]
    memory_mb: Option<u64>,

    /// Las vCPU máximas de cada servicio, como `4`, o `0.5` para media.
    #[arg(long, value_name = "VCPU", value_parser = positive_cpus)]
    cpus: Option<f64>,

    /// Las réplicas máximas de cada servicio.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    replicas: Option<u64>,

    /// Lo que pueden sumar todos los volúmenes del espacio, en GB.
    #[arg(long = "volume-gb", value_name = "GB", value_parser = clap::value_parser!(u64).range(1..))]
    volume_gb: Option<u64>,
}

fn positive_cpus(typed: &str) -> Result<f64, String> {
    typed
        .trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|cpus| cpus.is_finite() && *cpus > 0.0)
        .ok_or_else(|| {
            format!("`{typed}` no es un número de vCPU. Escribe, por ejemplo, `4` o `0.5`")
        })
}

pub async fn run(client: &ApiClient, command: CustomPlanCommand, format: Format) -> Result<()> {
    match command {
        CustomPlanCommand::List => list(client, format).await,
        CustomPlanCommand::Create(args) => create(client, args, format).await,
        CustomPlanCommand::Update(args) => update(client, args, format).await,
        CustomPlanCommand::Renew { id } => renew(client, &id, format).await,
        CustomPlanCommand::Archive { id } => archive(client, &id, format).await,
    }
}

async fn list(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.custom_plans().await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!();
    custom_plan_table(&answer.body.plans).print_or(
        "Todavía no hay planes a medida. fundaia plans custom create <espacio> --name <nombre> --monthly <euros> --included <euros>"
            .style(theme::muted()),
    );
    let links = payment_link_lines(&answer.body.plans);
    if !links.is_empty() {
        println!();
        for line in links {
            println!("  {line}");
        }
    }
    println!();
    Ok(())
}

async fn create(client: &ApiClient, args: CreateArgs, format: Format) -> Result<()> {
    let workspace_id = workspace_id_of(client, &args.workspace).await?;
    let fields = creation_fields(workspace_id, args)?;
    let answer = client.create_custom_plan(&fields).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_saved("preparado", &answer.body);
    print_offer(&answer.body);
    println!(
        "    {}",
        "Lo verá en Facturación de su espacio, con su botón de pago.".style(theme::muted())
    );
    println!();
    Ok(())
}

async fn update(client: &ApiClient, args: UpdateArgs, format: Format) -> Result<()> {
    let fields = change_fields(&args)?;
    if fields == CustomPlanFields::default() {
        return Err(Refused::invalid(
            "no hay nada que cambiar. Pasa al menos una opción, como --name, --monthly, --included o un límite",
        )
        .into());
    }
    let answer = client.update_custom_plan(&args.id, &fields).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_saved("cambiado", &answer.body);
    print_offer(&answer.body);
    println!();
    Ok(())
}

async fn renew(client: &ApiClient, id: &str, format: Format) -> Result<()> {
    let answer = client.renew_custom_plan(id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_saved("ofrecido 7 días más", &answer.body);
    print_offer(&answer.body);
    println!();
    Ok(())
}

async fn archive(client: &ApiClient, id: &str, format: Format) -> Result<()> {
    let answer = client.archive_custom_plan(id).await?;
    if format.is_json() {
        match &answer {
            Some(answer) => output::emit(&answer.raw),
            None => output::emit(&serde_json::json!({ "archived": id })),
        }
        return Ok(());
    }
    let name = answer.map_or_else(
        || id.to_owned(),
        |answer| format!("\"{}\"", sanitise::plain(&answer.body.name)),
    );
    println!(
        "  {} Plan a medida {name} archivado. Ya no se ofrece.",
        theme::CHECK.style(theme::success())
    );
    Ok(())
}

async fn workspace_id_of(client: &ApiClient, reference: &str) -> Result<String> {
    match client.find_workspace(Some(reference)).await {
        Ok(workspace) => Ok(workspace.id),
        Err(error)
            if reference.starts_with(WORKSPACE_ID_PREFIX) && classify(&error) == Exit::NotFound =>
        {
            Ok(reference.to_owned())
        }
        Err(error) if classify(&error) == Exit::NotFound => Err(Refused::not_found(format!(
            "no estás en ningún espacio llamado `{reference}`. Para el de un cliente, usa su id (wsp_…)"
        ))
        .into()),
        Err(error) => Err(error),
    }
}

fn creation_fields(workspace_id: String, args: CreateArgs) -> Result<CustomPlanFields> {
    let mut fields = limit_fields(&args.limits)?;
    fields.workspace_id = Some(workspace_id);
    fields.name = Some(args.name);
    fields.monthly_cents = Some(args.monthly.value());
    fields.included_cents = Some(args.included.value());
    Ok(fields)
}

fn change_fields(args: &UpdateArgs) -> Result<CustomPlanFields> {
    let mut fields = limit_fields(&args.limits)?;
    fields.name = args.name.clone();
    fields.monthly_cents = args.monthly.map(Cents::value);
    fields.included_cents = args.included.map(Cents::value);
    Ok(fields)
}

fn limit_fields(limits: &LimitArgs) -> Result<CustomPlanFields> {
    let volume_mb_ceiling = limits
        .volume_gb
        .map(|gigabytes| {
            gigabytes
                .checked_mul(MEGABYTES_PER_GIGABYTE)
                .ok_or_else(|| Refused::invalid(format!("{gigabytes} GB no caben en ningún disco")))
        })
        .transpose()?;
    Ok(CustomPlanFields {
        memory_mb_per_service: limits.memory_mb,
        cpus_per_service: limits.cpus,
        replicas_per_service: limits.replicas,
        volume_mb_ceiling,
        ..CustomPlanFields::default()
    })
}

fn status_cell(status: CustomPlanStatus) -> Cell {
    match status {
        CustomPlanStatus::Offered => Cell::styled("ofrecido", theme::warning()),
        CustomPlanStatus::Subscribed => Cell::styled("contratado", theme::success()),
        CustomPlanStatus::Archived => Cell::styled("archivado", theme::muted()),
        CustomPlanStatus::Expired => Cell::styled("caducado", theme::danger()),
        CustomPlanStatus::Unknown => Cell::styled("", theme::muted()),
    }
}

fn custom_plan_limits(plan: &CustomPlan) -> String {
    limits_words(
        plan.memory_mb_per_service,
        plan.cpus_per_service,
        plan.replicas_per_service,
        plan.volume_mb_ceiling,
    )
}

fn offer_expiry(plan: &CustomPlan) -> String {
    match (plan.status, plan.offer_expires_at.as_deref()) {
        (CustomPlanStatus::Offered | CustomPlanStatus::Expired, Some(expires_at)) => {
            time::calendar_day(expires_at)
        }
        _ => String::new(),
    }
}

fn workspace_of(plan: &CustomPlan) -> String {
    sanitise::plain(plan.workspace_name.as_deref().unwrap_or(&plan.workspace_id))
}

fn payment_link_lines(plans: &[CustomPlan]) -> Vec<String> {
    plans
        .iter()
        .filter_map(|plan| {
            plan.payment_url.as_deref().map(|url| {
                format!(
                    "El enlace de pago de \"{}\" para {} es {}",
                    sanitise::plain(&plan.name),
                    workspace_of(plan),
                    sanitise::plain(url),
                )
            })
        })
        .collect()
}

fn offer_lines(plan: &CustomPlan) -> Vec<String> {
    let valid_until = plan
        .offer_expires_at
        .as_deref()
        .filter(|_| plan.status == CustomPlanStatus::Offered)
        .map(|expires_at| format!("Válido hasta el {}.", time::calendar_day(expires_at)));
    let payment_link = plan
        .payment_url
        .as_deref()
        .map(|url| format!("El enlace de pago es {}", sanitise::plain(url)));
    valid_until.into_iter().chain(payment_link).collect()
}

fn print_offer(plan: &CustomPlan) {
    for line in offer_lines(plan) {
        println!("    {line}");
    }
}

fn custom_plan_table(plans: &[CustomPlan]) -> Table {
    let mut table = Table::new(&[
        "id", "espacio", "plan", "al mes", "incluido", "límites", "caduca", "estado",
    ]);
    for plan in plans {
        table.push(vec![
            Cell::styled(plan.id.clone(), theme::muted()),
            Cell::plain(workspace_of(plan)),
            Cell::styled(sanitise::plain(&plan.name), theme::strong()),
            Cell::plain(cents_words(plan.monthly_cents)),
            Cell::plain(cents_words(plan.included_cents)),
            Cell::styled(custom_plan_limits(plan), theme::muted()),
            Cell::plain(offer_expiry(plan)),
            status_cell(plan.status),
        ]);
    }
    table
}

fn print_saved(verb: &str, plan: &CustomPlan) {
    let workspace = workspace_of(plan);
    println!();
    println!(
        "  {} Plan a medida {} {verb} para {}, de {}/mes con {} de uso incluido.",
        theme::CHECK.style(theme::success()),
        format!("\"{}\"", sanitise::plain(&plan.name)).style(theme::strong()),
        workspace.style(theme::strong()),
        cents_words(plan.monthly_cents),
        cents_words(plan.included_cents),
    );
    println!("    {}", custom_plan_limits(plan).style(theme::muted()));
    println!("    {}", plan.id.style(theme::muted()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[derive(Parser)]
    struct Harness {
        #[command(subcommand)]
        command: CustomPlanCommand,
    }

    fn parsed(arguments: &[&str]) -> Result<CustomPlanCommand, clap::Error> {
        Harness::try_parse_from(std::iter::once("custom").chain(arguments.iter().copied()))
            .map(|harness| harness.command)
    }

    fn created(arguments: &[&str]) -> CustomPlanFields {
        let mut all = vec![
            "create",
            "clinica",
            "--name",
            "Clínica",
            "--monthly",
            "45,50",
            "--included",
            "45",
        ];
        all.extend_from_slice(arguments);
        match parsed(&all) {
            Ok(CustomPlanCommand::Create(args)) => {
                creation_fields("wsp_1".to_owned(), args).unwrap_or_default()
            }
            _ => CustomPlanFields::default(),
        }
    }

    fn changed(arguments: &[&str]) -> CustomPlanFields {
        let mut all = vec!["update", "cpl_1"];
        all.extend_from_slice(arguments);
        match parsed(&all) {
            Ok(CustomPlanCommand::Update(args)) => change_fields(&args).unwrap_or_default(),
            _ => CustomPlanFields::default(),
        }
    }

    const CUSTOM_PLANS: &str = r#"{ "plans": [
        { "id": "cpl_1", "workspaceId": "wsp_1", "workspaceName": "Clínica Norte", "name": "Clínica",
          "monthlyCents": 4500, "includedCents": 4500, "memoryMbPerService": 4096, "cpusPerService": 4,
          "replicasPerService": 3, "volumeMbCeiling": 102400, "status": "offered",
          "createdAt": "2026-11-16T10:00:00.000Z", "offerExpiresAt": "2026-11-23T10:00:00.000Z",
          "paymentUrl": "https://panel.example.test/pagar/tok_norte" },
        { "id": "cpl_2", "workspaceId": "wsp_2", "workspaceName": null, "name": "Tienda",
          "monthlyCents": 9900, "includedCents": 12000, "memoryMbPerService": null, "cpusPerService": null,
          "replicasPerService": null, "volumeMbCeiling": null, "status": "subscribed",
          "createdAt": "2026-11-01T10:00:00.000Z", "offerExpiresAt": "2026-11-08T10:00:00.000Z",
          "paymentUrl": null },
        { "id": "cpl_3", "workspaceId": "wsp_3", "workspaceName": "Taller Sur", "name": "Taller",
          "monthlyCents": 3000, "includedCents": 3000, "memoryMbPerService": null, "cpusPerService": null,
          "replicasPerService": null, "volumeMbCeiling": null, "status": "expired",
          "createdAt": "2026-11-02T10:00:00.000Z", "offerExpiresAt": "2026-11-09T10:00:00.000Z",
          "paymentUrl": null }
    ] }"#;

    const CUSTOM_PLAN_FROM_AN_OLDER_SERVER: &str = r#"{ "id": "cpl_4", "workspaceId": "wsp_4",
        "name": "Antiguo", "monthlyCents": 1000, "includedCents": 1000, "status": "offered" }"#;

    fn custom_plans() -> Vec<CustomPlan> {
        serde_json::from_str::<crate::api::models::billing::CustomPlansPage>(CUSTOM_PLANS)
            .expect("the custom plans the server sends parse")
            .plans
    }

    #[test]
    fn it_should_send_the_monthly_fee_in_cents() {
        assert_eq!(created(&[]).monthly_cents, Some(4_550));
    }

    #[test]
    fn it_should_send_the_included_usage_in_cents() {
        assert_eq!(created(&[]).included_cents, Some(4_500));
    }

    #[test]
    fn it_should_send_the_volume_ceiling_in_megabytes() {
        assert_eq!(
            created(&["--volume-gb", "100"]).volume_mb_ceiling,
            Some(102_400)
        );
    }

    #[test]
    fn it_should_leave_out_a_limit_nobody_passed() {
        let body = serde_json::to_value(created(&["--memory-mb", "4096"])).unwrap_or_default();
        assert!(body.get("replicasPerService").is_none());
    }

    #[test]
    fn it_should_read_half_a_vcpu_written_with_a_comma() {
        assert_eq!(created(&["--cpus", "0,5"]).cpus_per_service, Some(0.5));
    }

    #[test]
    fn it_should_refuse_zero_replicas() {
        assert!(parsed(&["update", "cpl_1", "--replicas", "0"]).is_err());
    }

    #[test]
    fn it_should_refuse_a_fee_with_fractions_of_a_cent() {
        assert!(parsed(&["update", "cpl_1", "--monthly", "45,505"]).is_err());
    }

    #[test]
    fn it_should_change_only_what_was_passed() {
        assert_eq!(
            serde_json::to_value(changed(&["--replicas", "3"])).unwrap_or_default(),
            serde_json::json!({ "replicasPerService": 3 })
        );
    }

    #[test]
    fn it_should_have_nothing_to_change_without_options() {
        assert_eq!(changed(&[]), CustomPlanFields::default());
    }

    #[test]
    fn it_should_name_the_workspace_of_each_custom_plan() {
        let table = theme::silenced(|| custom_plan_table(&custom_plans()).rendered());
        assert!(table.contains("Clínica Norte"));
    }

    #[test]
    fn it_should_fall_back_to_the_workspace_id_without_its_name() {
        let table = theme::silenced(|| custom_plan_table(&custom_plans()).rendered());
        assert!(table.contains("wsp_2"));
    }

    #[test]
    fn it_should_say_a_subscribed_plan_is_contracted() {
        let table = theme::silenced(|| custom_plan_table(&custom_plans()).rendered());
        assert!(table.contains("contratado"));
    }

    #[test]
    fn it_should_list_the_limits_of_a_custom_plan() {
        assert_eq!(
            custom_plan_limits(&custom_plans()[0]),
            "4 GB de memoria, 4 vCPU y 3 réplicas por servicio; volúmenes hasta 100 GB"
        );
    }

    #[test]
    fn it_should_say_a_plan_without_limits_has_none() {
        assert_eq!(custom_plan_limits(&custom_plans()[1]), "sin límites");
    }

    #[test]
    fn it_should_read_an_expired_status() {
        assert_eq!(custom_plans()[2].status, CustomPlanStatus::Expired);
    }

    #[test]
    fn it_should_read_a_status_it_does_not_know_as_unknown() {
        let status = serde_json::from_str::<CustomPlanStatus>(r#""paused""#).ok();
        assert_eq!(status, Some(CustomPlanStatus::Unknown));
    }

    #[test]
    fn it_should_say_an_expired_plan_has_expired() {
        let table = theme::silenced(|| custom_plan_table(&custom_plans()[2..]).rendered());
        assert!(table.contains("caducado"));
    }

    #[test]
    fn it_should_put_the_offer_expiry_in_the_table() {
        let table = theme::silenced(|| custom_plan_table(&custom_plans()[..1]).rendered());
        assert!(table.contains("23 nov 2026"));
    }

    #[test]
    fn it_should_show_when_an_expired_offer_ran_out() {
        assert_eq!(offer_expiry(&custom_plans()[2]), "9 nov 2026");
    }

    #[test]
    fn it_should_leave_the_expiry_of_a_subscribed_plan_out() {
        assert_eq!(offer_expiry(&custom_plans()[1]), "");
    }

    #[test]
    fn it_should_read_a_custom_plan_from_a_server_without_offer_expiry() {
        assert!(serde_json::from_str::<CustomPlan>(CUSTOM_PLAN_FROM_AN_OLDER_SERVER).is_ok());
    }

    #[test]
    fn it_should_print_the_payment_link_of_an_offered_plan() {
        assert_eq!(
            payment_link_lines(&custom_plans()[..1]),
            vec!["El enlace de pago de \"Clínica\" para Clínica Norte es https://panel.example.test/pagar/tok_norte"]
        );
    }

    #[test]
    fn it_should_print_a_payment_link_only_for_offered_plans() {
        assert_eq!(payment_link_lines(&custom_plans()).len(), 1);
    }

    #[test]
    fn it_should_say_until_when_a_saved_offer_is_valid() {
        assert_eq!(
            offer_lines(&custom_plans()[0]),
            vec![
                "Válido hasta el 23 nov 2026.",
                "El enlace de pago es https://panel.example.test/pagar/tok_norte"
            ]
        );
    }

    #[test]
    fn it_should_print_nothing_about_an_offer_for_a_subscribed_plan() {
        assert!(offer_lines(&custom_plans()[1]).is_empty());
    }

    #[test]
    fn it_should_take_the_plan_to_renew_by_its_id() {
        assert!(matches!(
            parsed(&["renew", "cpl_1"]),
            Ok(CustomPlanCommand::Renew { id }) if id == "cpl_1"
        ));
    }

    #[test]
    fn it_should_refuse_to_renew_without_a_plan() {
        assert!(parsed(&["renew"]).is_err());
    }
}
