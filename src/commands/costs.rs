use anyhow::{bail, Result};
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{
    AlertPreference, BudgetChange, BudgetStatus, CostForecast, CostWindow, Saving,
    SavingApplication, ServiceCostLine,
};
use crate::output::Format;
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;
use crate::render::time;

const MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

pub fn euro_words(micros: i64) -> String {
    if micros > 0 && micros < 5_000 {
        return "menos de 1 céntimo".to_owned();
    }
    let cents = (micros as f64 / 10_000.0).round() as i64;
    let sign = if cents < 0 { "−" } else { "" };
    let whole = (cents.abs() / 100).to_string();
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }
    format!("{sign}{grouped},{:02} €", cents.abs() % 100)
}

fn shifted_day_words(iso: &str, shift_millis: i64) -> String {
    time::epoch_millis(iso).map_or_else(
        || "sin fecha".to_owned(),
        |millis| {
            let (_, month, day) =
                time::civil_from_days((millis + shift_millis).div_euclid(86_400_000));
            format!("{day} {}", MONTHS[(month - 1) as usize])
        },
    )
}

pub fn day_words(iso: &str) -> String {
    shifted_day_words(iso, -1)
}

pub fn first_day_words(iso: &str) -> String {
    shifted_day_words(iso, 3 * 3_600_000)
}

fn window_words(window: &CostWindow) -> String {
    let kind = if window.kind == "billing-period" {
        "periodo de facturación"
    } else {
        "mes natural"
    };
    format!(
        "{kind}, del {} al {}",
        first_day_words(&window.from),
        day_words(&window.to)
    )
}

fn print_forecast(forecast: &CostForecast, window: &CostWindow, with_plan: bool) {
    println!(
        "  {} {}",
        "gastado   ".style(theme::muted()),
        euro_words(forecast.spent_micros).style(theme::strong())
    );
    println!(
        "  {} {} {}",
        "previsión ".style(theme::muted()),
        euro_words(forecast.projected_micros).style(theme::strong()),
        format!("a {} por día", euro_words(forecast.daily_rate_micros)).style(theme::muted())
    );
    if with_plan && forecast.included_micros > 0 {
        let beyond = if forecast.beyond_plan_micros == 0 {
            "cabe en el uso incluido".to_owned()
        } else {
            format!(
                "{} de exceso sobre lo incluido",
                euro_words(forecast.beyond_plan_micros)
            )
        };
        println!(
            "  {} {} {}",
            "factura   ".style(theme::muted()),
            euro_words(forecast.projected_bill_micros).style(theme::strong()),
            beyond.style(theme::muted())
        );
    }
    println!("  {}", window_words(window).style(theme::muted()),);
    if let Some(note) = &forecast.note {
        println!("  {}", sanitise::plain(note).style(theme::warning()));
    }
}

fn service_table(services: &[ServiceCostLine], with_project: bool) {
    let mut headers = vec!["servicio"];
    if with_project {
        headers.push("proyecto");
    }
    headers.extend(["gastado", "al día", "previsión"]);
    let mut table = Table::new(&headers);
    for line in services {
        let mut name = sanitise::plain(line.service_name.as_deref().unwrap_or("servicio borrado"));
        if let Some(environment) = line.environment_name.as_deref() {
            if environment != "production" && !environment.is_empty() {
                name = format!("{name} ({})", sanitise::plain(environment));
            }
        }
        let mut row = vec![Cell::styled(
            name,
            if line.live {
                theme::strong()
            } else {
                theme::muted()
            },
        )];
        if with_project {
            row.push(Cell::plain(sanitise::plain(
                line.project_name.as_deref().unwrap_or(""),
            )));
        }
        row.push(Cell::plain(euro_words(line.forecast.spent_micros)));
        row.push(Cell::styled(
            euro_words(line.forecast.daily_rate_micros),
            theme::muted(),
        ));
        row.push(Cell::styled(
            euro_words(line.forecast.projected_micros),
            theme::strong(),
        ));
        table.push(row);
    }
    table.print_or("Nada ha costado nada todavía este mes.".style(theme::muted()));
}

fn budget_line(status: &BudgetStatus) -> String {
    format!(
        "{} de {} ({} %); al ritmo actual, {} % a fin de mes; al 100 %, {}",
        euro_words(status.spent_micros),
        euro_words(status.budget_micros),
        status.percent,
        status.projected_percent,
        action_words(&status.action)
    )
}

fn budget_style(status: &BudgetStatus) -> owo_colors::Style {
    if status.over_budget {
        theme::danger()
    } else if status.percent >= 80 || status.projected_over {
        theme::warning()
    } else {
        theme::success()
    }
}

pub fn action_words(action: &str) -> &str {
    match action {
        "sleep" => "dormir las aplicaciones",
        _ => "solo avisar",
    }
}

fn unbilled_notice() {
    println!(
        "  {}",
        "Este espacio no tiene plan, así que su consumo no se factura y no hay gasto que prever."
            .style(theme::muted())
    );
}

pub async fn costs(
    client: &ApiClient,
    project: Option<&str>,
    workspace: Option<&str>,
    format: Format,
) -> Result<()> {
    if let Some(reference) = project {
        let found = client.find_project(reference).await?;
        let answer = client.project_costs(&found.id).await?;
        if format.answered_in_json(&answer.raw) {
            return Ok(());
        }
        let costs = &answer.body;
        println!();
        println!(
            "  {}",
            sanitise::plain(&costs.project_name).style(theme::strong())
        );
        if !costs.billed {
            unbilled_notice();
            return Ok(());
        }
        print_forecast(&costs.forecast, &costs.window, false);
        if let Some(status) = &costs.budget {
            println!(
                "  {} {}",
                "presupuesto".style(theme::muted()),
                budget_line(status).style(budget_style(status))
            );
        }
        println!();
        service_table(&costs.services, false);
        return Ok(());
    }

    let found = client.find_workspace(workspace).await?;
    let answer = client.workspace_costs(&found.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let costs = &answer.body;
    println!();
    println!("  {}", sanitise::plain(&found.name).style(theme::strong()));
    if !costs.billed {
        unbilled_notice();
        return Ok(());
    }
    print_forecast(&costs.forecast, &costs.window, true);
    println!();
    service_table(&costs.services, true);
    Ok(())
}

pub struct BudgetRequest<'a> {
    pub project: &'a str,
    pub amount: Option<String>,
    pub action: Option<String>,
}

pub fn euros_of_micros(micros: i64) -> String {
    format!(
        "{},{:02}",
        micros / 1_000_000,
        (micros % 1_000_000) / 10_000
    )
}

pub fn budget_change(
    amount: Option<&str>,
    action: Option<&str>,
    current_micros: Option<i64>,
) -> Result<Option<BudgetChange>> {
    let euros = match (amount, current_micros) {
        (Some(amount), _) => amount.trim().to_owned(),
        (None, Some(current)) if action.is_some() => euros_of_micros(current),
        (None, None) if action.is_some() => {
            bail!("Este proyecto no tiene presupuesto. Pon primero una cantidad, como `25`.")
        }
        (None, _) => return Ok(None),
    };
    Ok(Some(BudgetChange {
        euros,
        action: action.map(ToOwned::to_owned),
    }))
}

pub async fn budget(client: &ApiClient, request: BudgetRequest<'_>, format: Format) -> Result<()> {
    let project = client.find_project(request.project).await?;
    let current = if request.amount.is_none() {
        Some(client.project_budget(&project.id).await?)
    } else {
        None
    };
    let current_micros = current
        .as_ref()
        .and_then(|answer| answer.body.budget.as_ref())
        .map(|budget| budget.budget_micros);

    let answer = match budget_change(
        request.amount.as_deref(),
        request.action.as_deref(),
        current_micros,
    )? {
        Some(change) => client.set_project_budget(&project.id, &change).await?,
        None => match current {
            Some(answer) => answer,
            None => client.project_budget(&project.id).await?,
        },
    };

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let view = &answer.body;
    println!();
    println!(
        "  {}",
        sanitise::plain(&view.project_name).style(theme::strong())
    );
    match (&view.budget, &view.status) {
        (None, _) => println!(
            "  {}",
            format!(
                "Sin presupuesto. fundaia budget {} 25 --action notify",
                project.slug
            )
            .style(theme::muted())
        ),
        (Some(_), Some(status)) => {
            println!("  {}", budget_line(status).style(budget_style(status)));
        }
        (Some(budget), None) => println!(
            "  {} al mes; al 100 %, {}",
            euro_words(budget.budget_micros),
            action_words(&budget.action)
        ),
    }
    if !view.billed {
        unbilled_notice();
    }
    if !view.held.is_empty() {
        let names: Vec<String> = view
            .held
            .iter()
            .map(|one| sanitise::plain(&one.name))
            .collect();
        println!(
            "  {}",
            format!(
                "Dormidos por el presupuesto hasta que alguien los despierte, que son {}.",
                names.join(", ")
            )
            .style(theme::warning())
        );
    }
    if view
        .budget
        .as_ref()
        .is_some_and(|budget| budget.action == "sleep")
    {
        println!();
        let mut table = Table::new(&["al 100 %", "servicio", "por qué"]);
        for line in &view.sleep_plan {
            table.push(vec![
                Cell::styled(
                    if line.sleeps { "se duerme" } else { "sigue" },
                    if line.sleeps {
                        theme::warning()
                    } else {
                        theme::muted()
                    },
                ),
                Cell::plain(sanitise::plain(&line.name)),
                Cell::styled(
                    sanitise::plain(line.reason.as_deref().unwrap_or("es una aplicación")),
                    theme::muted(),
                ),
            ]);
        }
        table.print_or("");
    }
    Ok(())
}

pub struct SavingsRequest<'a> {
    pub project: Option<&'a str>,
    pub workspace: Option<&'a str>,
    pub verb: Option<&'a str>,
    pub id: Option<&'a str>,
    pub action: Option<&'a str>,
    pub confirm: Option<&'a str>,
}

pub fn chosen_action(saving: &Saving, requested: Option<&str>) -> Result<String> {
    if let Some(kind) = requested {
        return if saving.actions.iter().any(|action| action.kind == kind) {
            Ok(kind.to_owned())
        } else {
            let known: Vec<&str> = saving
                .actions
                .iter()
                .map(|action| action.kind.as_str())
                .collect();
            bail!(
                "Esa recomendación no se resuelve con {kind}. {}",
                if known.is_empty() {
                    "No tiene ninguna acción posible.".to_owned()
                } else {
                    format!("Las acciones posibles son {}.", known.join(", "))
                }
            )
        };
    }
    saving
        .actions
        .iter()
        .find(|action| !action.destroys)
        .map(|action| action.kind.clone())
        .ok_or_else(|| {
            anyhow::anyhow!(
                "Esta recomendación solo se resuelve borrando, con --action delete-environment --confirm <slug>"
            )
        })
}

fn print_savings(savings: &[Saving], total: i64, with_project: bool) {
    if savings.is_empty() {
        println!(
            "  {}",
            "Nada que recortar, porque todo lo que corre se usa.".style(theme::muted())
        );
        return;
    }
    println!(
        "  {} {}",
        "ahorro posible".style(theme::muted()),
        format!("{} al mes", euro_words(total)).style(theme::strong())
    );
    println!();
    for saving in savings {
        let worth = if saving.monthly_saving_micros > 0 {
            format!("~{} al mes", euro_words(saving.monthly_saving_micros))
        } else if saving.frees_memory_mb > 0 {
            format!("libera {} MB de la máquina", saving.frees_memory_mb)
        } else {
            "libera disco".to_owned()
        };
        let place = if with_project {
            format!(
                "{}: ",
                sanitise::plain(saving.project_name.as_deref().unwrap_or(""))
            )
        } else {
            String::new()
        };
        println!(
            "  {} {}",
            sanitise::plain(&saving.title).style(theme::strong()),
            worth.style(theme::success())
        );
        println!(
            "    {}",
            sanitise::plain(&saving.explanation).style(theme::muted())
        );
        let actions: Vec<String> = saving
            .actions
            .iter()
            .map(|action| format!("{} ({})", sanitise::plain(&action.label), action.kind))
            .collect();
        println!(
            "    {}{} {}",
            place.style(theme::muted()),
            saving.id.style(theme::accent()),
            if actions.is_empty() {
                "sin acción automática".to_owned()
            } else {
                actions.join(", ")
            }
            .style(theme::muted())
        );
        println!();
    }
}

pub async fn savings(
    client: &ApiClient,
    request: SavingsRequest<'_>,
    format: Format,
) -> Result<()> {
    let Some(reference) = request.project else {
        let workspace = client.find_workspace(request.workspace).await?;
        let answer = client.workspace_savings(&workspace.id).await?;
        if format.answered_in_json(&answer.raw) {
            return Ok(());
        }
        println!();
        println!(
            "  {}",
            sanitise::plain(&workspace.name).style(theme::strong())
        );
        print_savings(&answer.body.savings, answer.body.total_monthly_micros, true);
        return Ok(());
    };

    let project = client.find_project(reference).await?;
    let Some(verb) = request.verb else {
        let answer = client.project_savings(&project.id).await?;
        if format.answered_in_json(&answer.raw) {
            return Ok(());
        }
        println!();
        println!(
            "  {}",
            sanitise::plain(&project.name).style(theme::strong())
        );
        print_savings(
            &answer.body.savings,
            answer.body.total_monthly_micros,
            false,
        );
        return Ok(());
    };

    let Some(id) = request.id else {
        bail!(
            "Falta la recomendación. Pon su id en fundaia savings {} {verb} <id>",
            project.slug
        );
    };

    if verb == "dismiss" {
        client.dismiss_saving(&project.id, id).await?;
        if format.is_json() {
            crate::output::emit(&serde_json::json!({ "dismissed": id }));
        } else {
            println!(
                "  {} Descartada. No volverá a salir mientras no cambie.",
                theme::CHECK.style(theme::success())
            );
        }
        return Ok(());
    }

    let page = client.project_savings(&project.id).await?;
    let Some(saving) = page.body.savings.iter().find(|saving| saving.id == id) else {
        bail!(
            "No hay ninguna recomendación {id} en {}. Míralas con fundaia savings {}",
            project.slug,
            project.slug
        );
    };
    let action = chosen_action(saving, request.action)?;
    let answer = client
        .apply_saving(
            &project.id,
            id,
            &SavingApplication {
                action,
                confirm: request.confirm.map(ToOwned::to_owned),
            },
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&answer.body.summary)
    );
    Ok(())
}

pub async fn digest_preview(
    client: &ApiClient,
    workspace: Option<&str>,
    format: Format,
) -> Result<()> {
    let found = client.find_workspace(workspace).await?;
    let answer = client.digest_preview(&found.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!();
    println!(
        "  {}",
        sanitise::plain(&answer.body.subject).style(theme::strong())
    );
    println!();
    for line in answer.body.text.lines() {
        println!("  {}", sanitise::plain(line));
    }
    Ok(())
}

pub async fn digest_send(
    client: &ApiClient,
    workspace: Option<&str>,
    format: Format,
) -> Result<()> {
    let found = client.find_workspace(workspace).await?;
    let answer = client.send_digest_to_me(&found.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!(
        "  {} Enviado a {}.",
        theme::CHECK.style(theme::success()),
        sanitise::plain(answer.body.to.as_deref().unwrap_or("tu correo"))
    );
    Ok(())
}

pub async fn digest_switch(
    client: &ApiClient,
    workspace: Option<&str>,
    enabled: bool,
    format: Format,
) -> Result<()> {
    let found = client.find_workspace(workspace).await?;
    let preference = AlertPreference {
        kind: "digest".to_owned(),
        enabled,
    };
    client.set_alert_preference(&found.id, &preference).await?;
    if format.answered_in_json(&preference) {
        return Ok(());
    }
    let words = if enabled {
        "Recibirás el resumen cada lunes a las 08:00."
    } else {
        "Ya no recibirás el resumen semanal de este espacio."
    };
    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        words,
        format!("({})", sanitise::plain(&found.name)).style(theme::muted())
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::{SavingAction, SavingEnvironment};

    fn saving(actions: Vec<SavingAction>) -> Saving {
        Saving {
            id: "environment-idle.env_1".to_owned(),
            kind: "environment-idle".to_owned(),
            project_id: "prj_1".to_owned(),
            project_name: None,
            environment: SavingEnvironment {
                name: "pr-7".to_owned(),
                slug: "pr-7".to_owned(),
                is_default: false,
            },
            service: None,
            title: String::new(),
            explanation: String::new(),
            monthly_saving_micros: 0,
            frees_memory_mb: 0,
            frees_disk_mb: 0,
            actions,
        }
    }

    fn action(kind: &str, destroys: bool) -> SavingAction {
        SavingAction {
            kind: kind.to_owned(),
            label: String::new(),
            destroys,
            confirmation: None,
        }
    }

    #[test]
    fn it_should_write_euros_the_spanish_way() {
        assert_eq!(euro_words(1_234_567_890), "1.234,57 €");
    }

    #[test]
    fn it_should_say_less_than_a_cent_rather_than_zero() {
        assert_eq!(euro_words(1_200), "menos de 1 céntimo");
    }

    #[test]
    fn it_should_name_the_last_day_a_window_covers() {
        assert_eq!(day_words("2026-10-31T23:00:00.000Z"), "31 oct");
    }

    #[test]
    fn it_should_name_the_first_day_of_a_month_that_starts_in_madrid() {
        assert_eq!(first_day_words("2026-09-30T22:00:00.000Z"), "1 oct");
    }

    #[test]
    fn it_should_read_a_budget_as_the_amount_typed() {
        assert_eq!(
            budget_change(Some("25,50"), None, None)
                .unwrap()
                .unwrap()
                .euros,
            "25,50"
        );
    }

    #[test]
    fn it_should_only_read_when_nothing_changes() {
        assert!(budget_change(None, None, Some(25_000_000))
            .unwrap()
            .is_none());
    }

    #[test]
    fn it_should_keep_the_amount_when_only_the_action_changes() {
        assert_eq!(
            budget_change(None, Some("sleep"), Some(25_500_000))
                .unwrap()
                .unwrap()
                .euros,
            "25,50"
        );
    }

    #[test]
    fn it_should_refuse_an_action_without_a_budget() {
        assert!(budget_change(None, Some("sleep"), None).is_err());
    }

    #[test]
    fn it_should_pick_the_action_that_destroys_nothing() {
        let found = saving(vec![
            action("expire-environment", false),
            action("delete-environment", true),
        ]);
        assert_eq!(chosen_action(&found, None).unwrap(), "expire-environment");
    }

    #[test]
    fn it_should_never_pick_a_destructive_action_on_its_own() {
        let found = saving(vec![action("delete-environment", true)]);
        assert!(chosen_action(&found, None).is_err());
    }

    #[test]
    fn it_should_refuse_an_action_the_recommendation_does_not_offer() {
        let found = saving(vec![action("lower-memory", false)]);
        assert!(chosen_action(&found, Some("enable-sleep")).is_err());
    }

    #[test]
    fn it_should_say_what_the_budget_does_at_its_limit() {
        assert_eq!(action_words("sleep"), "dormir las aplicaciones");
    }
}
