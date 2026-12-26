use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use crate::config::Config;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::theme;

#[derive(Args)]
pub struct UseArgs {
    /// The profile's name, as `fundaia profiles` lists it.
    #[arg(id = "saved_profile", value_name = "PROFILE")]
    pub profile: String,
}

pub fn list(format: Format) -> Result<()> {
    let summaries = Config::load()?.summaries();

    if format.is_json() {
        format.emit(&serde_json::json!({ "profiles": summaries }));
        return Ok(());
    }

    if summaries.is_empty() {
        println!("  No hay perfiles. Entra con `fundaia login`.");
        return Ok(());
    }

    let mut table = Table::new(&["", "perfil", "instancia"]);
    for summary in &summaries {
        table.push(vec![
            if summary.current {
                Cell::styled("●", theme::success())
            } else {
                Cell::plain("")
            },
            Cell::styled(summary.name.as_str(), theme::strong()),
            Cell::plain(summary.url.as_str()),
        ]);
    }
    table.print();
    println!();
    println!(
        "  {}",
        "`fundaia use <perfil>` cambia el de siempre; `--profile <perfil>` lo cambia para un solo comando."
            .style(theme::muted())
    );
    Ok(())
}

pub fn select(name: &str, format: Format) -> Result<()> {
    let mut config = Config::load()?;
    config.select(name)?;
    config.save()?;

    if format.is_json() {
        format.emit(&serde_json::json!({ "current": name }));
        return Ok(());
    }

    println!(
        "  {} A partir de ahora, los comandos usan el perfil `{}`.",
        theme::CHECK.style(theme::success()),
        name.style(theme::strong())
    );
    Ok(())
}
