use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::site::{SiteAnalytics, SiteExclusion, SiteFunnel};
use crate::api::models::AnalyticsEntry;
use crate::commands::analytics;
use crate::commands::analytics::{
    country_label, device_label, plain_label, print_entries, print_series, range_words,
};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::number::grouped;
use crate::render::{number, sanitise, theme};

#[derive(Subcommand)]
pub enum SiteCommand {
    /// Visitors, pages, sources, campaigns, devices and countries of the
    /// public website, and the sign-up funnel, which says how many new accounts
    /// reached each step. With --json, the report as the server gives it.
    Analytics(SiteAnalyticsArgs),

    /// Take one account out of the measurement, for whoever objects to it. It
    /// forgets how the account arrived, deletes the sign-up steps of the
    /// workspaces it created and never records them again. Owner only.
    Exclude {
        /// The email of the account, or its id (usr_…).
        account: String,

        /// The same account, typed back.
        #[arg(long)]
        confirm: Option<String>,
    },
}

#[derive(Args)]
pub struct SiteAnalyticsArgs {
    /// 24h, 7d, 30d, 90d or 12m.
    #[arg(long, default_value = "7d", value_parser = analytics::RANGES)]
    pub range: String,
}

pub async fn run(client: &ApiClient, command: SiteCommand, format: Format) -> Result<()> {
    match command {
        SiteCommand::Analytics(SiteAnalyticsArgs { range }) => {
            analytics(client, &range, format).await
        }
        SiteCommand::Exclude { account, confirm } => {
            exclude(client, &account, confirm.as_deref(), format).await
        }
    }
}

const STEP_WIDTH: usize = 26;

pub async fn analytics(client: &ApiClient, range: &str, format: Format) -> Result<()> {
    let answer = client.site_analytics(range).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print_site(&answer.body);
    Ok(())
}

pub async fn exclude(
    client: &ApiClient,
    account: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let Some(confirmation) = confirmation.filter(|typed| typed.trim() == account.trim()) else {
        return Err(Refused::invalid(format!(
            "sacar `{account}` de la medición olvida cómo llegó, borra los pasos del alta de los espacios que creó y no los vuelve a medir. No se puede deshacer. Repite la cuenta con --confirm {account}."
        ))
        .into());
    };
    let answer = client
        .exclude_from_site_analytics(account, confirmation)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    println!("{}", exclusion_words(&answer.body.exclusion));
    Ok(())
}

fn exclusion_words(exclusion: &SiteExclusion) -> String {
    let spaces = match exclusion.workspaces {
        1 => "con su espacio".to_owned(),
        count => format!("con sus {count} espacios"),
    };
    format!(
        "  {} fuera de la medición, {spaces}.",
        sanitise::plain(&exclusion.user_id)
    )
}

fn print_site(site: &SiteAnalytics) {
    println!();
    println!(
        "  {} {}",
        "Medición de la web".style(theme::strong()),
        format!("({})", range_words(&site.range)).style(theme::muted()),
    );
    for note in notes_of(site) {
        println!("  {}", note.style(theme::muted()));
    }
    if site.measuring.visits {
        println!();
        println!(
            "  {} {:>9}",
            "Visitantes      ".style(theme::muted()),
            grouped(site.totals.visitors).style(theme::strong()),
        );
        println!(
            "  {} {:>9}",
            "Páginas abiertas".style(theme::muted()),
            grouped(site.totals.pageviews).style(theme::strong()),
        );
        print_series(&site.series);
        print_entries("Páginas", breakdown(site, "path"), plain_label);
        print_entries("Sitios de origen", breakdown(site, "referrer"), plain_label);
        print_entries("Campañas", breakdown(site, "campaign"), plain_label);
        print_entries(
            "Piezas de cada campaña",
            breakdown(site, "content"),
            plain_label,
        );
        print_entries("Dispositivos", breakdown(site, "device"), device_label);
        print_countries(site);
    }
    print_funnel(&site.funnel);
    println!();
}

fn breakdown<'a>(site: &'a SiteAnalytics, dimension: &str) -> &'a [AnalyticsEntry] {
    site.breakdowns
        .get(dimension)
        .map_or(&[][..], |entries| entries.as_slice())
}

fn print_countries(site: &SiteAnalytics) {
    let countries = breakdown(site, "country");
    if !knows_countries(countries) {
        return;
    }
    print_entries("Países", countries, country_label);
    if let Some(source) = &site.country_source {
        println!(
            "    {}",
            format!(
                "{} ({})",
                sanitise::plain(&source.text),
                sanitise::plain(&source.href)
            )
            .style(theme::muted())
        );
    }
}

fn knows_countries(countries: &[AnalyticsEntry]) -> bool {
    countries
        .iter()
        .any(|entry| entry.value != "(desconocido)" && entry.value != "(otras)")
}

fn notes_of(site: &SiteAnalytics) -> Vec<&'static str> {
    let mut notes = Vec::new();
    if !site.measuring.visits {
        notes.push("El recuento de visitas está apagado en este servidor, así que solo verás el embudo de alta.");
    }
    if site.measuring.visits && site.measuring.countries.is_none() {
        notes.push("Los países saldrán cuando el servidor tenga la base de DB-IP.");
    }
    notes
}

fn print_funnel(funnel: &SiteFunnel) {
    println!();
    println!(
        "  {} {}",
        "Embudo de alta".style(theme::emphasis()),
        format!("({} cuentas nuevas)", grouped(funnel.sign_ups)).style(theme::muted()),
    );
    for step in &funnel.steps {
        let name = step_words(&step.step);
        let padding = STEP_WIDTH.saturating_sub(name.chars().count());
        println!(
            "    {name}{} {:>8}  {}",
            " ".repeat(padding),
            grouped(step.reached),
            share_words(step.of_previous, "del paso anterior").style(theme::muted()),
        );
    }
    let activation = &funnel.activation;
    if activation.old_enough_for7d > 0 {
        println!();
        println!(
            "  {} de {} cuentas con 7 días despliegan en esos 7 días {}",
            grouped(activation.within7d).style(theme::strong()),
            grouped(activation.old_enough_for7d),
            share_words(activation.share7d, "").style(theme::muted()),
        );
    }
}

fn share_words(share: Option<f64>, of_what: &str) -> String {
    match share {
        None => String::new(),
        Some(value) if of_what.is_empty() => format!("({} %)", number::decimal(value, 1)),
        Some(value) => format!("{} % {of_what}", number::decimal(value, 1)),
    }
}

fn step_words(step: &str) -> String {
    match step {
        "signed-up" => "Crean la cuenta".to_owned(),
        "onboarding-seen" => "Ven la bienvenida".to_owned(),
        "named" => "Ponen nombre al proyecto".to_owned(),
        "checkout-opened" => "Abren el pago".to_owned(),
        "paid" => "Pagan".to_owned(),
        "project" => "Crean un proyecto".to_owned(),
        "deployed" => "Despliegan con éxito".to_owned(),
        "domain" => "Añaden un dominio propio".to_owned(),
        other => sanitise::plain(other),
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::api::models::site::SiteMeasuring;
    use crate::cli::{Cli, Command};

    fn entry(value: &str) -> AnalyticsEntry {
        AnalyticsEntry {
            value: value.to_owned(),
            count: 1,
        }
    }

    #[test]
    fn it_should_say_which_account_left_the_measurement_and_with_how_many_workspaces() {
        let exclusion = SiteExclusion {
            user_id: "usr_1".to_owned(),
            workspaces: 2,
        };
        assert_eq!(
            exclusion_words(&exclusion),
            "  usr_1 fuera de la medición, con sus 2 espacios."
        );
    }

    #[test]
    fn it_should_name_every_step_of_the_funnel_in_spanish() {
        assert_eq!(step_words("checkout-opened"), "Abren el pago");
    }

    #[test]
    fn it_should_keep_a_step_it_does_not_know() {
        assert_eq!(step_words("nuevo"), "nuevo");
    }

    #[test]
    fn it_should_hide_the_countries_while_every_one_is_unknown() {
        assert!(!knows_countries(&[entry("(desconocido)")]));
    }

    #[test]
    fn it_should_show_the_countries_once_one_is_known() {
        assert!(knows_countries(&[entry("(desconocido)"), entry("ES")]));
    }

    #[test]
    fn it_should_say_the_share_of_the_previous_step() {
        assert_eq!(
            share_words(Some(50.0), "del paso anterior"),
            "50,0 % del paso anterior"
        );
    }

    #[test]
    fn it_should_say_nothing_without_a_share() {
        assert_eq!(share_words(None, "del paso anterior"), "");
    }

    #[test]
    fn it_should_say_when_the_countries_wait_for_the_database() {
        let site = SiteAnalytics {
            measuring: SiteMeasuring {
                visits: true,
                countries: None,
            },
            ..SiteAnalytics::default()
        };
        assert_eq!(
            notes_of(&site),
            vec!["Los países saldrán cuando el servidor tenga la base de DB-IP."]
        );
    }

    #[test]
    fn it_should_read_the_report_of_the_server() {
        let site: SiteAnalytics = serde_json::from_str(
            r#"{"range":"7d","measuring":{"visits":true,"behaviour":true,"countries":"2026-12"},"countrySource":{"text":"IP Geolocation by DB-IP","href":"https://db-ip.com"},"totals":{"pageviews":3,"visitors":2},"series":[],"breakdowns":{"country":[{"value":"ES","count":2}]},"funnel":{"signUps":1,"steps":[{"step":"signed-up","reached":1,"ofPrevious":null}],"activation":{"within7d":0,"oldEnoughFor7d":0,"share7d":null}}}"#,
        )
        .unwrap();
        assert_eq!(site.measuring.countries.as_deref(), Some("2026-12"));
    }

    #[test]
    fn it_should_read_the_range_of_the_site_analytics() {
        let cli = Cli::try_parse_from(["fundaia", "site", "analytics", "--range", "30d"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Site { command: SiteCommand::Analytics(SiteAnalyticsArgs { range }) } if range == "30d"
        ));
    }

    #[test]
    fn it_should_read_the_account_and_its_confirmation_to_exclude_from_the_site_analytics() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "site",
            "exclude",
            "ana@example.com",
            "--confirm",
            "ana@example.com",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Site { command: SiteCommand::Exclude { account, confirm: Some(typed) } } if account == "ana@example.com" && typed == "ana@example.com"
        ));
    }

    #[test]
    fn it_should_refuse_a_range_the_site_analytics_do_not_know() {
        assert!(Cli::try_parse_from(["fundaia", "site", "analytics", "--range", "1y"]).is_err());
    }
}
