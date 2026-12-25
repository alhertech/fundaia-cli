use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{AnalyticsEntry, AnalyticsPoint, ProjectAnalytics, ServiceAnalytics};
use crate::commands::consumption::sparkline;
use crate::output::Format;
use crate::render::number::grouped;
use crate::render::table::{display_width, truncate, Cell, Table};
use crate::render::{number, sanitise, theme};

#[derive(Args)]
pub struct AnalyticsArgs {
    pub project: String,

    /// The service; the whole project when omitted.
    pub service: Option<String>,

    /// 24h, 7d, 30d, 90d or 12m.
    #[arg(long, default_value = "7d", value_parser = RANGES)]
    pub range: String,
}

pub const RANGES: [&str; 5] = ["24h", "7d", "30d", "90d", "12m"];

const LISTED: usize = 6;

const LABEL_WIDTH: usize = 28;

const BAR_WIDTH: usize = 16;

pub async fn run(client: &ApiClient, args: &AnalyticsArgs, format: Format) -> Result<()> {
    match args.service.as_deref() {
        Some(reference) => service(client, &args.project, reference, &args.range, format).await,
        None => project(client, &args.project, &args.range, format).await,
    }
}

async fn service(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    range: &str,
    format: Format,
) -> Result<()> {
    let (project, service) = client.locate(project_reference, service_reference).await?;
    let answer = client
        .service_analytics(&project.id, &service.id, range)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print_service(&answer.body);
    Ok(())
}

async fn project(
    client: &ApiClient,
    project_reference: &str,
    range: &str,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let answer = client.project_analytics(&project.id, range).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print_project(&sanitise::plain(&project.name), &answer.body);
    Ok(())
}

fn print_service(analytics: &ServiceAnalytics) {
    let environment = analytics.environment.as_ref().map_or(String::new(), |one| {
        format!(", {}", sanitise::plain(&one.name))
    });
    println!();
    println!(
        "  {}{} {}",
        sanitise::plain(&analytics.service.name).style(theme::strong()),
        environment.style(theme::muted()),
        format!("({})", range_words(&analytics.range)).style(theme::muted()),
    );
    if !analytics.service.enabled {
        println!(
            "  {}",
            "La analítica está apagada. Enciéndela con fundaia settings <proyecto> <servicio> --analytics on"
                .style(theme::warning())
        );
    }
    if analytics.service.host.is_none() && analytics.totals.requests == 0 {
        println!(
            "  {}",
            "Sin dirección pública no pasa nada por la pasarela. Publícalo con fundaia expose <proyecto> <servicio>"
                .style(theme::muted())
        );
    }
    println!();
    println!(
        "  {} {:>9}  {}",
        "Visitantes    ".style(theme::muted()),
        grouped(analytics.totals.visitors).style(theme::strong()),
        change_word(analytics.change.visitors),
    );
    println!(
        "  {} {:>9}  {}",
        "Páginas vistas".style(theme::muted()),
        grouped(analytics.totals.pageviews).style(theme::strong()),
        change_word(analytics.change.pageviews),
    );
    if let Some(views) = analytics.totals.views_per_visitor {
        println!(
            "  {} {:>9}",
            "Por visitante ".style(theme::muted()),
            decimal_word(views),
        );
    }
    println!(
        "  {} {:>9}",
        "Hoy           ".style(theme::muted()),
        format!("{} visitantes", grouped(analytics.today.visitors)),
    );
    print_series(&analytics.series);

    print_entries("Páginas", &analytics.top.paths, plain_label);
    print_entries("Fuentes", &analytics.top.sources, plain_label);
    print_entries("Campañas", &analytics.top.campaigns, plain_label);
    print_entries("Países", &analytics.top.countries, country_label);
    print_entries("Navegadores", &analytics.top.browsers, plain_label);
    print_entries("Sistemas", &analytics.top.systems, plain_label);
    print_entries("Dispositivos", &analytics.top.devices, device_label);

    let statuses: Vec<String> = ["2xx", "3xx", "4xx", "5xx"]
        .iter()
        .map(|class| {
            format!(
                "{class} {}",
                grouped(analytics.statuses.get(*class).copied().unwrap_or(0))
            )
        })
        .collect();
    println!();
    println!(
        "  {} {}",
        "Respuestas".style(theme::muted()),
        statuses.join(", ")
    );
    println!();
}

fn print_project(name: &str, analytics: &ProjectAnalytics) {
    println!();
    println!(
        "  {} {}",
        name.style(theme::strong()),
        format!("({})", range_words(&analytics.range)).style(theme::muted()),
    );
    let visitors = format!(
        "{} visitantes {}",
        grouped(analytics.totals.visitors).style(theme::strong()),
        change_word(analytics.change.visitors),
    );
    let pageviews = format!(
        "{} páginas vistas {}",
        grouped(analytics.totals.pageviews).style(theme::strong()),
        change_word(analytics.change.pageviews),
    );
    println!("  {}, {}", visitors.trim_end(), pageviews.trim_end());
    print_series(&analytics.series);
    println!();

    let mut table = Table::new(&["servicio", "visitantes", "páginas", "cambio", "hoy"]);
    for glance in &analytics.services {
        table.push(vec![
            Cell::styled(
                sanitise::plain(&glance.service.name),
                if glance.service.enabled {
                    theme::strong()
                } else {
                    theme::muted()
                },
            ),
            Cell::plain(grouped(glance.totals.visitors)),
            Cell::plain(grouped(glance.totals.pageviews)),
            Cell::drawn(change_word(glance.change.visitors)),
            Cell::styled(grouped(glance.today.visitors), theme::muted()),
        ]);
    }
    table.print_or("Ningún servicio de este entorno tiene dirección pública todavía.");
    println!();
}

pub(crate) fn print_series(series: &[AnalyticsPoint]) {
    let visitors: Vec<u64> = series.iter().map(|point| point.visitors).collect();
    if visitors.iter().all(|value| *value == 0) {
        return;
    }
    println!();
    println!(
        "  {} {}",
        "visitantes".style(theme::muted()),
        sparkline(&visitors).style(theme::accent())
    );
}

pub(crate) fn print_entries(title: &str, entries: &[AnalyticsEntry], label: fn(&str) -> String) {
    if entries.is_empty() {
        return;
    }
    let highest = entries
        .iter()
        .map(|entry| entry.count)
        .max()
        .unwrap_or(1)
        .max(1);
    println!();
    println!("  {}", title.style(theme::emphasis()));
    for entry in entries.iter().take(LISTED) {
        let shown = truncate(&label(&entry.value), LABEL_WIDTH);
        let padding = LABEL_WIDTH.saturating_sub(display_width(&shown));
        println!(
            "    {shown}{} {:>8}  {}",
            " ".repeat(padding),
            grouped(entry.count),
            bar(entry.count, highest).style(theme::accent()),
        );
    }
}

pub(crate) fn plain_label(value: &str) -> String {
    sanitise::plain(value)
}

pub(crate) fn country_label(value: &str) -> String {
    match flag_of(value) {
        Some(flag) => format!("{flag} {value}"),
        None => sanitise::plain(value),
    }
}

pub(crate) fn device_label(value: &str) -> String {
    match value {
        "desktop" => "Ordenador".to_owned(),
        "mobile" => "Móvil".to_owned(),
        "tablet" => "Tableta".to_owned(),
        other => sanitise::plain(other),
    }
}

pub fn flag_of(code: &str) -> Option<String> {
    if code.len() != 2 || !code.chars().all(|letter| letter.is_ascii_uppercase()) {
        return None;
    }
    code.chars()
        .map(|letter| char::from_u32(0x1F1E6 + (letter as u32 - 'A' as u32)))
        .collect()
}

pub fn bar(count: u64, highest: u64) -> String {
    let filled = ((count * BAR_WIDTH as u64).div_ceil(highest.max(1))) as usize;
    "▇".repeat(filled.clamp(1, BAR_WIDTH))
}

fn decimal_word(value: f64) -> String {
    number::decimal(value, 1)
}

pub fn change_word(change: Option<f64>) -> String {
    match change {
        None => String::new(),
        Some(value) if value > 0.0 => format!("▲ {} %", decimal_word(value))
            .style(theme::success())
            .to_string(),
        Some(value) if value < 0.0 => format!("▼ {} %", decimal_word(-value))
            .style(theme::danger())
            .to_string(),
        Some(_) => "= 0 %".style(theme::muted()).to_string(),
    }
}

pub fn range_words(range: &str) -> &str {
    match range {
        "24h" => "últimas 24 horas",
        "30d" => "últimos 30 días",
        "90d" => "últimos 90 días",
        "12m" => "últimos 12 meses",
        _ => "últimos 7 días",
    }
}

pub fn switch_of(value: &str) -> Result<bool, String> {
    match value.trim().to_lowercase().as_str() {
        "on" | "true" | "si" | "sí" | "yes" => Ok(true),
        "off" | "false" | "no" => Ok(false),
        other => Err(format!("\"{other}\" no es on ni off")),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::cli::{Cli, Command};

    #[test]
    fn it_should_group_thousands_with_dots() {
        assert_eq!(grouped(1_234_567), "1.234.567");
    }

    #[test]
    fn it_should_leave_four_digits_alone() {
        assert_eq!(grouped(1234), "1234");
    }

    #[test]
    fn it_should_draw_a_flag_from_a_country_code() {
        assert_eq!(flag_of("ES").as_deref(), Some("🇪🇸"));
    }

    #[test]
    fn it_should_draw_no_flag_for_an_unknown_country() {
        assert_eq!(flag_of("(desconocido)"), None);
    }

    #[test]
    fn it_should_fill_the_bar_of_the_top_entry() {
        assert_eq!(bar(10, 10).chars().count(), BAR_WIDTH);
    }

    #[test]
    fn it_should_never_draw_an_empty_bar() {
        assert_eq!(bar(1, 1_000_000).chars().count(), 1);
    }

    #[test]
    fn it_should_read_off_as_false() {
        assert_eq!(switch_of("off"), Ok(false));
    }

    #[test]
    fn it_should_read_on_as_true() {
        assert_eq!(switch_of("On"), Ok(true));
    }

    #[test]
    fn it_should_refuse_a_switch_it_does_not_know() {
        assert!(switch_of("quizá").is_err());
    }

    #[test]
    fn it_should_name_the_period() {
        assert_eq!(range_words("30d"), "últimos 30 días");
    }

    #[test]
    fn it_should_read_the_analytics_of_a_whole_project() {
        let cli =
            Cli::try_parse_from(["fundaia", "analytics", "tienda", "--range", "30d"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Analytics(AnalyticsArgs { service: None, .. })
        ));
    }

    #[test]
    fn it_should_refuse_a_period_it_does_not_know() {
        assert!(Cli::try_parse_from(["fundaia", "analytics", "tienda", "--range", "1y"]).is_err());
    }
}
