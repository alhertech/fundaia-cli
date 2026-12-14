use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::billing::{BillingStanding, ServiceUsage, StorageUsage, WorkspaceBilling};
use crate::api::models::CostForecast;
use crate::commands::costs::{day_words, euro_words, first_day_words};
use crate::commands::plans::{cents_words, megabytes_words, plan_summary};
use crate::output::{self, Format};
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;

const MIB_PER_GIB: f64 = 1024.0;

const SECONDS_PER_HOUR: f64 = 3600.0;

const MILLIS_PER_SECOND: f64 = 1000.0;

const BYTES_PER_KIB: u64 = 1024;

pub async fn show(client: &ApiClient, reference: Option<&str>, format: Format) -> Result<()> {
    let workspace = client.find_workspace(reference).await?;
    if format.is_json() {
        let answer = client.workspace_billing(&workspace.id).await?;
        output::emit(&answer.raw);
        return Ok(());
    }

    let (billing, costs) = tokio::join!(
        client.workspace_billing(&workspace.id),
        client.workspace_costs(&workspace.id)
    );
    let billing = billing?.body;
    let costs = costs?.body;

    println!();
    println!(
        "  {}",
        sanitise::plain(&workspace.name).style(theme::strong())
    );
    let Some(plan) = billing.plan.as_ref() else {
        println!("  {}", unplanned_words(&billing).style(theme::muted()));
        offered_custom_plan(&billing);
        println!();
        return Ok(());
    };

    for (label, value) in summary_lines(&billing, &plan.name) {
        println!("  {} {value}", label.style(theme::muted()));
    }
    if costs.billed {
        println!(
            "  {} {}",
            "previsión ".style(theme::muted()),
            forecast_words(&costs.forecast)
        );
    }
    if let Some(storage) = &billing.storage {
        println!(
            "  {} {}",
            "volúmenes ".style(theme::muted()),
            storage_words(storage)
        );
    }
    if let Some((sentence, style)) = standing_words(&billing) {
        println!("  {}", sentence.style(style));
    }

    println!();
    service_table(&billing.services)
        .print_or("Nada consumido todavía en este periodo.".style(theme::muted()));
    offered_custom_plan(&billing);
    println!();
    Ok(())
}

fn unplanned_words(billing: &WorkspaceBilling) -> &'static str {
    if billing.governed {
        "Este espacio no tiene plan ni suscripción. Mira los planes con `fundaia plans` y contrata en la web, en Facturación."
    } else {
        "Este espacio está exento, así que su consumo no se factura."
    }
}

fn summary_lines(billing: &WorkspaceBilling, plan_name: &str) -> Vec<(&'static str, String)> {
    let mut lines = vec![
        (
            "plan      ",
            format!(
                "{}, {}/mes con {} de uso incluido",
                sanitise::plain(plan_name),
                cents_words(billing.monthly_cents),
                cents_words(billing.included_cents)
            ),
        ),
        ("periodo   ", period_words(billing)),
        ("consumido ", cents_words(billing.accrued_cents)),
        ("incluido  ", cents_words(billing.included_cents)),
        ("exceso    ", cents_words(billing.overage_cents)),
    ];
    if let Some(limit) = billing.hard_limit_cents {
        lines.push(("límite    ", format!("{} al mes", cents_words(limit))));
    }
    lines
}

fn period_words(billing: &WorkspaceBilling) -> String {
    match (&billing.period_start, &billing.period_end) {
        (Some(start), Some(end)) => format!("del {} al {}", first_day_words(start), day_words(end)),
        _ => "sin fecha".to_owned(),
    }
}

fn forecast_words(forecast: &CostForecast) -> String {
    let beyond = if forecast.beyond_plan_micros == 0 {
        "cabe en el uso incluido".to_owned()
    } else {
        format!(
            "{} de exceso sobre lo incluido",
            euro_words(forecast.beyond_plan_micros)
        )
    };
    format!(
        "{} de uso al cerrar el periodo, factura {} ({beyond})",
        euro_words(forecast.projected_micros),
        euro_words(forecast.projected_bill_micros)
    )
}

fn storage_words(storage: &StorageUsage) -> String {
    let ceiling = storage.ceiling_mb.map_or_else(
        || "sin tope".to_owned(),
        |ceiling| format!("tope del plan {}", megabytes_words(Some(ceiling))),
    );
    format!(
        "{} ocupados de {} reservados, {ceiling}",
        bytes_words(storage.used_bytes),
        megabytes_words(Some(storage.committed_mb))
    )
}

fn standing_words(billing: &WorkspaceBilling) -> Option<(String, owo_colors::Style)> {
    match billing.standing {
        BillingStanding::Warning => {
            let of = if billing.hard_limit_cents.is_some() {
                "tu límite de gasto"
            } else {
                "lo incluido"
            };
            billing.warning_percent.map(|percent| {
                (
                    format!("Llevas el {percent} % de {of}."),
                    theme::warning(),
                )
            })
        }
        BillingStanding::Suspended => Some((
            "Suspendido. No se puede desplegar hasta que se suba el límite de gasto o entre el pago."
                .to_owned(),
            theme::danger(),
        )),
        BillingStanding::Unbilled | BillingStanding::Active | BillingStanding::Unknown => None,
    }
}

fn offered_custom_plan(billing: &WorkspaceBilling) {
    if let Some(offered) = &billing.offered_custom_plan {
        println!();
        println!(
            "  {} {}",
            format!(
                "Tienes un plan a medida preparado, \"{}\", de",
                sanitise::plain(&offered.name)
            )
            .style(theme::accent()),
            plan_summary(offered)
        );
        println!(
            "  {}",
            "Se contrata en la web, en Facturación.".style(theme::muted())
        );
    }
}

fn service_table(services: &[ServiceUsage]) -> Table {
    let mut table = Table::new(&["servicio", "memoria", "CPU", "volumen", "salida", "importe"]);
    for service in services {
        table.push(vec![
            Cell::styled(
                sanitise::plain(
                    service
                        .service_name
                        .as_deref()
                        .unwrap_or("servicio borrado"),
                ),
                theme::strong(),
            ),
            Cell::plain(format!(
                "{} GB·h",
                quantity_words(service.memory_mib_seconds / MIB_PER_GIB / SECONDS_PER_HOUR)
            )),
            Cell::plain(format!(
                "{} vCPU·h",
                quantity_words(service.cpu_millis / MILLIS_PER_SECOND / SECONDS_PER_HOUR)
            )),
            Cell::plain(format!(
                "{} GB·h",
                quantity_words(service.volume_mib_seconds / MIB_PER_GIB / SECONDS_PER_HOUR)
            )),
            Cell::plain(bytes_words(service.egress_bytes)),
            Cell::styled(euro_words(service.cost_micros), theme::strong()),
        ]);
    }
    table
}

fn quantity_words(value: f64) -> String {
    let digits = if value >= 100.0 {
        0
    } else if value >= 1.0 {
        1
    } else {
        2
    };
    let written = format!("{value:.digits$}");
    let trimmed = if written.contains('.') {
        written.trim_end_matches('0').trim_end_matches('.')
    } else {
        written.as_str()
    };
    trimmed.replace('.', ",")
}

fn bytes_words(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= BYTES_PER_KIB as f64 && unit < units.len() - 1 {
        value /= BYTES_PER_KIB as f64;
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} B");
    }
    format!("{} {}", quantity_words(value), units[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    const BILLING: &str = r#"{
        "workspaceId": "wsp_1", "standing": "warning", "subscribed": true, "governed": true,
        "plan": { "key": "hobby", "name": "Hobby", "monthlyCents": 1000, "includedCents": 1000,
                  "memoryMbPerService": 2048, "cpusPerService": 2, "replicasPerService": 2,
                  "volumeMbCeiling": 20480, "selfServe": true, "customPlanId": null },
        "periodStart": "2026-10-31T23:00:00.000Z", "periodEnd": "2026-11-30T23:00:00.000Z",
        "accruedMicros": 14200000, "accruedCents": 1420, "includedCents": 1000, "monthlyCents": 1000,
        "overageCents": 420, "hardLimitCents": null, "warningPercent": 100,
        "offeredCustomPlan": { "key": "custom", "name": "Clínica", "monthlyCents": 4500, "includedCents": 4500,
                  "memoryMbPerService": 4096, "cpusPerService": 4, "replicasPerService": 3,
                  "volumeMbCeiling": 102400, "selfServe": false, "customPlanId": "cpl_1" },
        "services": [
            { "serviceEnvironmentId": "sen_1", "serviceName": "api", "costMicros": 9100000,
              "memoryMibSeconds": 1327104000, "cpuMillis": 90000000, "volumeMibSeconds": 0,
              "egressBytes": 1610612736, "agentCostMicros": 0 }
        ],
        "daily": [],
        "storage": { "committedMb": 5120, "usedBytes": 1288490188, "occupancyPercent": 24,
                     "includedMb": null, "ceilingMb": 20480, "overageMb": 0, "overageMicros": 0, "planKey": "hobby" }
    }"#;

    fn billing() -> WorkspaceBilling {
        serde_json::from_str(BILLING).expect("the billing the server sends parses")
    }

    fn line(label: &str) -> String {
        let billing = billing();
        summary_lines(&billing, "Hobby")
            .into_iter()
            .find(|(name, _)| name.trim() == label)
            .map(|(_, value)| value)
            .unwrap_or_default()
    }

    fn service_row() -> String {
        theme::silenced(|| service_table(&billing().services).rendered())
            .lines()
            .find(|line| line.trim_start().starts_with("api"))
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn it_should_name_the_plan_with_its_fee_and_included_usage() {
        assert_eq!(line("plan"), "Hobby, 10 €/mes con 10 € de uso incluido");
    }

    #[test]
    fn it_should_name_the_days_of_the_billing_period() {
        assert_eq!(line("periodo"), "del 1 nov al 30 nov");
    }

    #[test]
    fn it_should_show_what_was_consumed_in_the_period() {
        assert_eq!(line("consumido"), "14,20 €");
    }

    #[test]
    fn it_should_show_the_overage_the_server_counted() {
        assert_eq!(line("exceso"), "4,20 €");
    }

    #[test]
    fn it_should_leave_out_a_spending_limit_nobody_set() {
        assert!(line("límite").is_empty());
    }

    #[test]
    fn it_should_break_each_service_down_with_its_egress() {
        assert_eq!(service_row(), "api 360 GB·h 25 vCPU·h 0 GB·h 1,5 GB 9,10 €");
    }

    #[test]
    fn it_should_say_how_much_of_the_included_usage_is_gone() {
        assert_eq!(
            standing_words(&billing()).map(|(sentence, _)| sentence),
            Some("Llevas el 100 % de lo incluido.".to_owned())
        );
    }

    #[test]
    fn it_should_say_what_the_volumes_occupy_against_the_ceiling() {
        assert_eq!(
            storage_words(&billing().storage.unwrap_or_default()),
            "1,2 GB ocupados de 5 GB reservados, tope del plan 20 GB"
        );
    }

    #[test]
    fn it_should_say_an_exempt_workspace_is_not_billed() {
        let mut exempt = billing();
        exempt.governed = false;
        assert!(unplanned_words(&exempt).contains("exento"));
    }

    #[test]
    fn it_should_read_a_billing_without_the_new_fields_from_an_older_server() {
        let older: WorkspaceBilling = serde_json::from_str(
            r#"{ "workspaceId": "wsp_1", "standing": "active", "subscribed": true, "governed": true,
                 "plan": null, "accruedCents": 120, "includedCents": 0, "monthlyCents": 0,
                 "services": [] }"#,
        )
        .expect("an older billing parses");
        assert_eq!(older.overage_cents, 0);
    }

    #[test]
    fn it_should_say_the_forecast_fits_in_the_included_usage() {
        let forecast = CostForecast {
            projected_micros: 8_000_000,
            projected_bill_micros: 10_000_000,
            ..CostForecast::default()
        };
        assert_eq!(
            forecast_words(&forecast),
            "8,00 € de uso al cerrar el periodo, factura 10,00 € (cabe en el uso incluido)"
        );
    }

    #[test]
    fn it_should_write_a_kilobyte_count_with_its_unit() {
        assert_eq!(bytes_words(2_048), "2 KB");
    }

    #[test]
    fn it_should_write_a_handful_of_bytes_as_bytes() {
        assert_eq!(bytes_words(512), "512 B");
    }
}
