use std::str::FromStr;

use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::billing::{Plan, PlanCatalogue, UnitPrices};
use crate::commands::analytics::grouped;
use crate::output::Format;
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;

mod custom;

pub const VAT_INCLUDED: &str = "IVA incluido";

const UNLIMITED: &str = "sin límite";

const MICROS_PER_CENT: u64 = 10_000;

const MICROS_PER_EURO: u64 = 1_000_000;

#[derive(Args)]
pub struct PlansArgs {
    #[command(subcommand)]
    command: Option<PlansCommand>,
}

impl PlansArgs {
    pub fn lists_the_catalogue(&self) -> bool {
        self.command.is_none()
    }
}

#[derive(Subcommand)]
enum PlansCommand {
    /// Los planes a medida que quien administra la instancia prepara para un
    /// espacio concreto, para verlos, crearlos, cambiarlos y archivarlos. Solo
    /// para quien administra la instancia.
    #[command(alias = "a-medida")]
    Custom {
        #[command(subcommand)]
        command: custom::CustomPlanCommand,
    },
}

pub async fn run(client: &ApiClient, args: PlansArgs, format: Format) -> Result<()> {
    match args.command {
        None => catalogue(client, format).await,
        Some(PlansCommand::Custom { command }) => custom::run(client, command, format).await,
    }
}

pub async fn catalogue(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.plan_catalogue().await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_catalogue(&answer.body);
    Ok(())
}

fn print_catalogue(catalogue: &PlanCatalogue) {
    println!();
    println!(
        "  {}  {}",
        "Planes".style(theme::strong()),
        VAT_INCLUDED.style(theme::muted())
    );
    println!();
    plan_table(&catalogue.plans).print_or("Esta instancia no ofrece planes.".style(theme::muted()));
    if !catalogue.plans.is_empty() {
        println!();
        println!(
            "  {}",
            "Memoria, vCPU y réplicas, por servicio; volúmenes, en total. Sin límite de proyectos, servicios, dominios ni miembros."
                .style(theme::muted())
        );
    }
    if let Some(prices) = &catalogue.prices {
        println!();
        println!(
            "  {}",
            "Lo que pase del uso incluido se cobra por lo que se usa.".style(theme::muted())
        );
        for (resource, price) in price_lines(prices) {
            println!("  {} {price}", resource.style(theme::muted()));
        }
    }
    println!();
    let (sentence, style) = availability(catalogue);
    println!("  {}", sentence.style(style));
    println!();
}

fn plan_table(plans: &[Plan]) -> Table {
    let mut table = Table::new(&[
        "plan",
        "al mes",
        "uso incluido",
        "memoria",
        "vCPU",
        "réplicas",
        "volúmenes",
    ]);
    for plan in plans {
        table.push(vec![
            Cell::styled(sanitise::plain(&plan.name), theme::strong()),
            Cell::plain(cents_words(plan.monthly_cents)),
            Cell::plain(cents_words(plan.included_cents)),
            Cell::plain(megabytes_words(plan.memory_mb_per_service)),
            Cell::plain(cpus_words(plan.cpus_per_service)),
            Cell::plain(count_words(plan.replicas_per_service)),
            Cell::plain(megabytes_words(plan.volume_mb_ceiling)),
        ]);
    }
    table
}

fn price_lines(prices: &UnitPrices) -> [(&'static str, String); 4] {
    [
        (
            "memoria",
            format!(
                "{}/GB al mes, de la que está en uso",
                micros_words(prices.memory_micros_per_gib_month)
            ),
        ),
        (
            "CPU    ",
            format!(
                "{}/vCPU al mes, de la consumida",
                micros_words(prices.cpu_micros_per_vcpu_month)
            ),
        ),
        (
            "volumen",
            format!(
                "{}/GB al mes, de lo que ocupa",
                micros_words(prices.volume_micros_per_gib_month)
            ),
        ),
        (
            "salida ",
            format!(
                "{}/GB, de lo que sale a internet",
                micros_words(prices.egress_micros_per_gib)
            ),
        ),
    ]
}

fn availability(catalogue: &PlanCatalogue) -> (&'static str, owo_colors::Style) {
    if !catalogue.selling {
        (
            "Esta instancia no cobra. No hay planes a la venta.",
            theme::muted(),
        )
    } else if !catalogue.seats_available {
        (
            "Sin plazas por ahora. No se pueden contratar hasta que haya sitio en el servidor.",
            theme::warning(),
        )
    } else {
        (
            "Quedan plazas. Se contrata en la web, en Facturación.",
            theme::success(),
        )
    }
}

pub fn plan_summary(plan: &Plan) -> String {
    format!(
        "{}/mes con {} de uso incluido",
        cents_words(plan.monthly_cents),
        cents_words(plan.included_cents)
    )
}

pub fn limits_words(
    memory_mb: Option<u64>,
    cpus: Option<f64>,
    replicas: Option<u64>,
    volume_mb: Option<u64>,
) -> String {
    if memory_mb.is_none() && cpus.is_none() && replicas.is_none() && volume_mb.is_none() {
        return "sin límites".to_owned();
    }
    let memory = memory_mb.map_or_else(
        || "memoria sin límite".to_owned(),
        |megabytes| format!("{} de memoria", megabytes_words(Some(megabytes))),
    );
    let cpus = cpus.map_or_else(
        || "vCPU sin límite".to_owned(),
        |cpus| format!("{} vCPU", cpus_words(Some(cpus))),
    );
    let replicas = match replicas {
        None => "réplicas sin límite".to_owned(),
        Some(1) => "1 réplica".to_owned(),
        Some(count) => format!("{count} réplicas"),
    };
    let volumes = volume_mb.map_or_else(
        || "volúmenes sin límite".to_owned(),
        |megabytes| format!("volúmenes hasta {}", megabytes_words(Some(megabytes))),
    );
    format!("{memory}, {cpus} y {replicas} por servicio; {volumes}")
}

pub fn micros_words(micros: i64) -> String {
    let sign = if micros < 0 { "−" } else { "" };
    let magnitude = micros.unsigned_abs();
    let whole = grouped(magnitude / MICROS_PER_EURO);
    let fraction = magnitude % MICROS_PER_EURO;
    if fraction == 0 {
        return format!("{sign}{whole} €");
    }
    let digits = format!("{fraction:06}");
    let trimmed = digits.trim_end_matches('0');
    let shown = if trimmed.len() < 2 {
        &digits[..2]
    } else {
        trimmed
    };
    format!("{sign}{whole},{shown} €")
}

pub fn cents_words(cents: u64) -> String {
    micros_words(i64::try_from(cents.saturating_mul(MICROS_PER_CENT)).unwrap_or(i64::MAX))
}

pub fn megabytes_words(megabytes: Option<u64>) -> String {
    let Some(megabytes) = megabytes else {
        return UNLIMITED.to_owned();
    };
    if megabytes < 1024 {
        return format!("{megabytes} MB");
    }
    let tenths = (megabytes * 10 + 512) / 1024;
    if tenths % 10 == 0 {
        format!("{} GB", grouped(tenths / 10))
    } else {
        format!("{},{} GB", grouped(tenths / 10), tenths % 10)
    }
}

fn cpus_words(cpus: Option<f64>) -> String {
    cpus.map_or_else(
        || UNLIMITED.to_owned(),
        |cpus| {
            let rounded = format!("{cpus:.2}");
            rounded
                .trim_end_matches('0')
                .trim_end_matches('.')
                .replace('.', ",")
        },
    )
}

fn count_words(count: Option<u64>) -> String {
    count.map_or_else(|| UNLIMITED.to_owned(), |count| count.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cents(u64);

impl Cents {
    pub fn value(self) -> u64 {
        self.0
    }
}

impl FromStr for Cents {
    type Err = String;

    fn from_str(typed: &str) -> Result<Self, Self::Err> {
        let refusal = || {
            format!("`{typed}` no es un importe en euros. Escribe, por ejemplo, `45`, `45,50` o `45.50`")
        };
        let text = typed.trim();
        let (whole, fraction) = match text.split_once([',', '.']) {
            Some((whole, fraction)) => (whole, fraction),
            None => (text, ""),
        };
        let digits_only = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty()
            || !digits_only(whole)
            || !digits_only(fraction)
            || fraction.len() > 2
            || (text.len() > whole.len() && fraction.is_empty())
        {
            return Err(refusal());
        }
        let euros: u64 = whole.parse().map_err(|_| refusal())?;
        let cents: u64 = format!("{fraction:0<2}").parse().map_err(|_| refusal())?;
        euros
            .checked_mul(100)
            .and_then(|whole_cents| whole_cents.checked_add(cents))
            .map(Cents)
            .ok_or_else(refusal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CATALOGUE: &str = r#"{
        "plans": [
            { "key": "hobby", "name": "Hobby", "monthlyCents": 1000, "includedCents": 1000,
              "memoryMbPerService": 2048, "cpusPerService": 2, "replicasPerService": 2,
              "volumeMbCeiling": 20480, "selfServe": true, "customPlanId": null },
            { "key": "pro", "name": "Pro", "monthlyCents": 3000, "includedCents": 3000,
              "memoryMbPerService": 6144, "cpusPerService": 6, "replicasPerService": 4,
              "volumeMbCeiling": 153600, "selfServe": true, "customPlanId": null }
        ],
        "creditPacks": [],
        "selling": true,
        "seatsAvailable": false,
        "prices": { "version": 3, "memoryMicrosPerGibMonth": 10000000, "cpuMicrosPerVcpuMonth": 20000000,
                    "volumeMicrosPerGibMonth": 150000, "egressMicrosPerGib": 50000 }
    }"#;

    fn catalogue() -> PlanCatalogue {
        serde_json::from_str(CATALOGUE).expect("the catalogue the server sends parses")
    }

    fn row_of(plan: &str) -> String {
        theme::silenced(|| plan_table(&catalogue().plans).rendered())
            .lines()
            .find(|line| line.trim_start().starts_with(plan))
            .unwrap_or_default()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn it_should_show_hobby_with_its_fee_usage_and_limits() {
        assert_eq!(row_of("Hobby"), "Hobby 10 € 10 € 2 GB 2 2 20 GB");
    }

    #[test]
    fn it_should_show_the_volume_ceiling_of_pro_in_gigabytes() {
        assert!(row_of("Pro").ends_with("150 GB"));
    }

    #[test]
    fn it_should_price_memory_per_gigabyte_and_month() {
        assert_eq!(
            price_lines(&catalogue().prices.unwrap_or_default())[0].1,
            "10 €/GB al mes, de la que está en uso"
        );
    }

    #[test]
    fn it_should_price_egress_in_cents_per_gigabyte() {
        assert_eq!(
            price_lines(&catalogue().prices.unwrap_or_default())[3].1,
            "0,05 €/GB, de lo que sale a internet"
        );
    }

    #[test]
    fn it_should_say_there_are_no_seats_left() {
        assert!(availability(&catalogue())
            .0
            .starts_with("Sin plazas por ahora"));
    }

    #[test]
    fn it_should_say_an_instance_that_does_not_charge_sells_nothing() {
        let mut free = catalogue();
        free.selling = false;
        assert!(availability(&free).0.contains("no cobra"));
    }

    #[test]
    fn it_should_take_seats_as_open_from_a_server_that_does_not_count_them() {
        let older: PlanCatalogue = serde_json::from_str(r#"{ "plans": [], "selling": true }"#)
            .expect("an older catalogue parses");
        assert!(older.seats_available);
    }

    #[test]
    fn it_should_write_a_price_under_a_cent_with_its_digits() {
        assert_eq!(micros_words(13_700), "0,0137 €");
    }

    #[test]
    fn it_should_write_whole_euros_without_decimals() {
        assert_eq!(cents_words(4_500), "45 €");
    }

    #[test]
    fn it_should_write_euros_and_cents_with_a_comma() {
        assert_eq!(cents_words(4_550), "45,50 €");
    }

    #[test]
    fn it_should_say_a_missing_limit_is_no_limit() {
        assert_eq!(megabytes_words(None), "sin límite");
    }

    #[test]
    fn it_should_write_half_a_gigabyte_of_memory_in_megabytes() {
        assert_eq!(megabytes_words(Some(512)), "512 MB");
    }

    #[test]
    fn it_should_write_a_gigabyte_and_a_half_with_a_comma() {
        assert_eq!(megabytes_words(Some(1_536)), "1,5 GB");
    }

    #[test]
    fn it_should_write_half_a_vcpu_with_a_comma() {
        assert_eq!(cpus_words(Some(0.5)), "0,5");
    }

    #[test]
    fn it_should_read_whole_euros_as_cents() {
        assert_eq!("45".parse::<Cents>(), Ok(Cents(4_500)));
    }

    #[test]
    fn it_should_read_euros_with_a_decimal_comma() {
        assert_eq!("45,50".parse::<Cents>(), Ok(Cents(4_550)));
    }

    #[test]
    fn it_should_read_euros_with_a_decimal_point() {
        assert_eq!("45.50".parse::<Cents>(), Ok(Cents(4_550)));
    }

    #[test]
    fn it_should_read_one_decimal_as_tens_of_cents() {
        assert_eq!("45,5".parse::<Cents>(), Ok(Cents(4_550)));
    }

    #[test]
    fn it_should_refuse_fractions_of_a_cent() {
        assert!("45,505".parse::<Cents>().is_err());
    }

    #[test]
    fn it_should_refuse_a_thousands_separator() {
        assert!("1.000,00".parse::<Cents>().is_err());
    }

    #[test]
    fn it_should_refuse_a_negative_amount() {
        assert!("-5".parse::<Cents>().is_err());
    }

    #[test]
    fn it_should_refuse_a_separator_with_nothing_after_it() {
        assert!("45,".parse::<Cents>().is_err());
    }

    #[test]
    fn it_should_refuse_an_amount_too_large_to_count_in_cents() {
        assert!("999999999999999999".parse::<Cents>().is_err());
    }
}
