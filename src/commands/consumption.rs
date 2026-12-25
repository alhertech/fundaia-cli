use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::Capacity;
use crate::output::Format;
use crate::render::table::{truncate, Cell, Table};
use crate::render::time::format_millis;
use crate::render::{number, theme, time};

pub async fn metrics(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    minutes: u32,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let samples = client.usage(&found.id, minutes).await?;

    if format.answered_in_json(&samples) {
        return Ok(());
    }

    let Some(latest) = samples.last() else {
        println!("Todavía no hay medidas de `{}`.", found.name);
        return Ok(());
    };

    let share = (latest.memory_bytes * 100)
        .checked_div(latest.memory_limit_bytes)
        .unwrap_or(0) as u32;

    println!();
    println!(
        "  {} {} mCPU",
        "cpu    ".style(theme::muted()),
        latest.cpu_millicores.style(theme::strong())
    );
    println!(
        "  {} {} MB de {} MB",
        "memoria".style(theme::muted()),
        (latest.memory_bytes / 1_000_000).style(theme::strong()),
        latest.memory_limit_bytes / 1_000_000,
    );
    println!("  {} {}", "límite ".style(theme::muted()), bar(share));
    println!();

    let cpu: Vec<u64> = samples
        .iter()
        .map(|sample| u64::from(sample.cpu_millicores))
        .collect();
    let memory: Vec<u64> = samples
        .iter()
        .map(|sample| sample.memory_bytes / 1_000_000)
        .collect();

    println!("  {} {}", "cpu    ".style(theme::muted()), sparkline(&cpu));
    println!(
        "  {} {}",
        "memoria".style(theme::muted()),
        sparkline(&memory)
    );
    println!(
        "  {}",
        format!("{} medidas de los últimos {minutes} minutos", samples.len()).style(theme::muted()),
    );
    println!();

    Ok(())
}

pub fn format_money(micros: u64) -> String {
    if micros == 0 {
        return "$0".to_string();
    }

    let dollars = micros as f64 / 1e6;
    if dollars < 0.01 {
        format!("{} $", number::decimal(dollars, 4))
    } else {
        format!("{} $", number::decimal(dollars, 2))
    }
}

pub fn format_tokens(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{} M", number::decimal(value as f64 / 1e6, 1))
    } else if value >= 1000 {
        format!("{} k", value / 1000)
    } else {
        value.to_string()
    }
}

pub async fn consumption(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    range: &str,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let page = client.consumption(&found.id, range).await?;

    if format.answered_in_json(&page) {
        return Ok(());
    }

    if !page.available {
        println!("`{}` no lleva cuenta de lo que gasta.", found.name);
        return Ok(());
    }

    println!();
    println!(
        "  {} {}",
        format!("gasto ({range})").style(theme::muted()),
        format_money(page.totals.cost_micros).style(theme::strong()),
    );
    println!(
        "  {} {}",
        "gasto total ".style(theme::muted()),
        format_money(page.lifetime.cost_micros).style(theme::strong()),
    );
    println!(
        "  {} {} ({} de media)",
        "peticiones  ".style(theme::muted()),
        page.totals.prompts.style(theme::strong()),
        format_money(page.totals.average_cost_micros),
    );
    println!(
        "  {} {}",
        "tokens      ".style(theme::muted()),
        format_tokens(page.totals.tokens.total()).style(theme::strong()),
    );
    println!();

    let mut table = Table::new(&["cuándo", "modelo", "tokens", "tardó", "coste"]);

    for prompt in &page.recent {
        table.push(vec![
            Cell::plain(time::when(&prompt.at)),
            Cell::styled(truncate(&prompt.model, 24), theme::muted()),
            Cell::plain(format_tokens(prompt.tokens.total())),
            Cell::styled(format_millis(prompt.duration_ms as i64), theme::muted()),
            Cell::styled(format_money(prompt.cost_micros), theme::strong()),
        ]);
    }

    if table.is_empty() {
        println!(
            "  {}",
            format!("`{}` todavía no ha contestado nada.", found.name).style(theme::muted())
        );
    } else {
        table.print();
    }
    println!();

    Ok(())
}

pub async fn agent_activity(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    range: &str,
    outcome: Option<&str>,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let page = client.agent_activity(&found.id, range, outcome).await?;

    if format.answered_in_json(&page) {
        return Ok(());
    }

    if !page.available {
        println!("`{}` no lleva cuenta de lo que le piden.", found.name);
        return Ok(());
    }

    println!();
    println!(
        "  {} {} ({} contestadas, {} fallidas, {} rechazadas)",
        format!("peticiones ({range})").style(theme::muted()),
        page.requests.style(theme::strong()),
        page.counts.answered,
        page.counts.failed,
        page.counts.rejected,
    );
    println!(
        "  {} {}",
        "contestadas       ".style(theme::muted()),
        format!("{}%", page.answered_percent).style(theme::strong()),
    );

    match &page.live {
        Some(live) => {
            println!(
                "  {} {} en curso, {} en cola (de {} a la vez, {} en espera)",
                "ahora mismo       ".style(theme::muted()),
                live.running.style(theme::strong()),
                live.queued,
                live.max_concurrent,
                live.max_queued,
            );

            for request in &live.requests {
                let state = if request.started_at.is_some() {
                    "en curso"
                } else {
                    "en cola"
                };
                println!(
                    "    {} {}",
                    format!("({state})").style(theme::muted()),
                    truncate(&first_line(&request.prompt_excerpt), 64),
                );
            }
        }
        None => println!(
            "  {} {}",
            "ahora mismo       ".style(theme::muted()),
            "el contenedor no está respondiendo".style(theme::muted()),
        ),
    }
    println!();

    let mut table = Table::new(&["cuándo", "resultado", "vía", "prompt", "tardó", "coste"]);

    for request in &page.entries {
        table.push(vec![
            Cell::plain(time::when(&request.at)),
            Cell::styled(outcome_label(request), outcome_style(&request.outcome)),
            Cell::styled(truncate(&request.route, 8), theme::muted()),
            Cell::plain(truncate(&first_line(&request.prompt_excerpt), 48)),
            Cell::styled(format_millis(request.duration_ms as i64), theme::muted()),
            Cell::styled(format_money(request.cost_micros), theme::strong()),
        ]);
    }

    if table.is_empty() {
        println!(
            "  {}",
            format!("A `{}` no le han pedido nada todavía.", found.name).style(theme::muted())
        );
    } else {
        table.print();
    }
    println!();

    Ok(())
}

fn outcome_label(request: &crate::api::models::AgentRequest) -> String {
    let word = match request.outcome.as_str() {
        "answered" => "contestada",
        "failed" => "falló",
        "rejected" => "rechazada",
        other => other,
    };

    match &request.detail {
        Some(detail) if !detail.is_empty() => format!("{word}: {detail}"),
        _ => word.to_string(),
    }
}

fn outcome_style(outcome: &str) -> owo_colors::Style {
    match outcome {
        "failed" => theme::danger(),
        "rejected" => theme::warning(),
        _ => theme::muted(),
    }
}

fn first_line(excerpt: &str) -> String {
    match excerpt.lines().next() {
        Some(line) if !line.trim().is_empty() => line.trim().to_string(),
        _ => String::new(),
    }
}

fn bar(percent: u32) -> String {
    let filled = (percent.min(100) as usize) / 5;
    let style = if percent > 90 {
        theme::danger()
    } else if percent > 70 {
        theme::warning()
    } else {
        theme::success()
    };

    format!(
        "{}{} {percent}%",
        "█".repeat(filled).style(style),
        "░".repeat(20 - filled).style(theme::muted()),
    )
}

pub fn sparkline(values: &[u64]) -> String {
    const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

    let Some(highest) = values.iter().copied().max() else {
        return String::new();
    };
    if highest == 0 {
        return BLOCKS[0].to_string().repeat(values.len());
    }

    values
        .iter()
        .map(|value| {
            let index = ((value * 7) / highest) as usize;
            BLOCKS[index.min(7)]
        })
        .collect()
}

pub async fn capacity(client: &ApiClient, format: Format) -> Result<()> {
    let capacity = client.capacity().await?;

    if format.answered_in_json(&capacity) {
        return Ok(());
    }

    println!();
    println!(
        "  {} de {} MB libres  {}",
        capacity.available_memory_mb.style(theme::strong()),
        capacity.total_memory_mb,
        capacity_detail(&capacity).style(theme::muted()),
    );
    println!(
        "  caben {} servicios más a 512 MB",
        capacity.remaining_at_default_size.style(theme::strong()),
    );
    println!(
        "  {}",
        format!(
            "puertos {} de {}",
            capacity.ports_in_use, capacity.ports_total
        )
        .style(theme::muted()),
    );

    if capacity.running_low {
        println!();
        println!(
            "  {} Queda poco sitio en esta máquina.",
            theme::PENDING.style(theme::warning()),
        );
    }
    println!();

    Ok(())
}

fn capacity_detail(capacity: &Capacity) -> String {
    match capacity.used_memory_mb {
        Some(used) => format!(
            "({used} en uso, {} de margen para el sistema; las filas prometen {})",
            capacity.reserved_memory_mb, capacity.committed_memory_mb
        ),
        None => format!(
            "({} para el sistema, {} comprometidos)",
            capacity.reserved_memory_mb, capacity.committed_memory_mb
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capacity_from(used_memory_mb: Option<u64>) -> Capacity {
        Capacity {
            total_memory_mb: 12_288,
            used_memory_mb,
            reserved_memory_mb: 2048,
            committed_memory_mb: 10_240,
            available_memory_mb: 8192,
            ports_in_use: 4,
            ports_total: 1000,
            remaining_at_default_size: 16,
            running_low: false,
        }
    }

    #[test]
    fn it_should_draw_one_block_per_reading() {
        assert_eq!(sparkline(&[1, 2, 3]).chars().count(), 3);
    }

    #[test]
    fn it_should_draw_the_largest_reading_at_full_height() {
        assert!(sparkline(&[1, 10]).ends_with('█'));
    }

    #[test]
    fn it_should_draw_a_flat_series_of_zeroes_at_the_floor() {
        assert_eq!(sparkline(&[0, 0, 0]), "▁▁▁");
    }

    #[test]
    fn it_should_draw_nothing_for_no_readings() {
        assert_eq!(sparkline(&[]), "");
    }

    #[test]
    fn it_should_fill_a_full_meter_completely() {
        assert!(bar(100).contains(&"█".repeat(20)));
    }

    #[test]
    fn it_should_leave_an_empty_meter_unfilled() {
        assert!(bar(0).contains(&"░".repeat(20)));
    }

    #[test]
    fn it_should_show_four_decimals_under_a_cent() {
        assert_eq!(format_money(3_400), "0,0034 $");
    }

    #[test]
    fn it_should_show_two_decimals_above_a_cent() {
        assert_eq!(format_money(1_250_000), "1,25 $");
    }

    #[test]
    fn it_should_print_nothing_spent_without_decimals() {
        assert_eq!(format_money(0), "$0");
    }

    #[test]
    fn it_should_abbreviate_thousands_of_tokens() {
        assert_eq!(format_tokens(23_578), "23 k");
    }

    #[test]
    fn it_should_abbreviate_millions_of_tokens() {
        assert_eq!(format_tokens(2_400_000), "2,4 M");
    }

    #[test]
    fn it_should_print_a_small_count_whole() {
        assert_eq!(format_tokens(511), "511");
    }

    #[test]
    fn it_should_count_cached_tokens_towards_the_total() {
        let counts = crate::api::models::TokenCounts {
            input_tokens: 1,
            output_tokens: 2,
            cache_read_tokens: 4,
            cache_creation_tokens: 8,
        };
        assert_eq!(counts.total(), 15);
    }

    #[test]
    fn it_should_say_what_is_in_use_when_the_server_reports_it() {
        assert!(capacity_detail(&capacity_from(Some(2048))).contains("2048 en uso"));
    }

    #[test]
    fn it_should_not_call_a_reservation_use_on_a_server_that_counts_reservations() {
        assert!(!capacity_detail(&capacity_from(None)).contains("en uso"));
    }
}
