use anyhow::{bail, Result};
use clap::Args;
use owo_colors::OwoColorize;

use crate::api::client::{escaped, ApiClient};
use crate::api::models::{PlatformChangelog, PlatformRelease};
use crate::changelog;
use crate::changelog::{history, Release};
use crate::output::Format;
use crate::render::time::relative_since;
use crate::render::{markdown, sanitise, theme};

#[derive(Args)]
pub struct ChangelogArgs {
    /// One version, with or without its `v`. The running one by default.
    ///
    /// Positional, and named `release` in the code, because `--version` is
    /// clap's and `propagate_version` hands it to every subcommand, so an
    /// argument called `version` collides with it before the parser is even
    /// built. The word somebody types is still a version.
    #[arg(value_name = "VERSION")]
    pub release: Option<String>,

    /// Every version, newest first.
    #[arg(long)]
    pub all: bool,

    /// What was published after a version, which is everything an upgrade brought.
    #[arg(long)]
    pub since: Option<String>,

    /// How many to show.
    #[arg(short = 'n', long)]
    pub count: Option<usize>,

    /// Which versions have run here, and since when.
    ///
    /// A different question from the changelog, which says what was published,
    /// while this says what was on this machine.
    #[arg(long)]
    pub history: bool,

    /// What the platform itself brought, read from the instance.
    ///
    /// The releases the instance publishes at /novedades, newest first, showing
    /// the newest by default, or one version, --since, --all or -n. It asks the
    /// profile's instance (or --url) and needs no token.
    #[arg(long, conflicts_with = "history")]
    pub platform: bool,
}

pub fn show(args: &ChangelogArgs, format: Format) -> Result<()> {
    let releases = changelog::releases();
    let current = env!("CARGO_PKG_VERSION");

    let chosen = match (&args.release, &args.since, args.all) {
        (Some(version), _, _) => match changelog::only(releases, version) {
            Some(release) => vec![release],
            None => bail!("no hay notas de la versión {version} en este binario"),
        },
        (_, Some(floor), _) => changelog::since(releases, floor),
        (_, _, true) => releases,
        _ => changelog::running(releases, current).into_iter().collect(),
    };

    let chosen = match args.count {
        Some(count) => chosen.into_iter().take(count).collect(),
        None => chosen,
    };

    if format.answered_in_json(&chosen) {
        return Ok(());
    }

    if chosen.is_empty() {
        println!();
        println!("  {}", "No hay nada nuevo escrito.".style(theme::muted()));
        println!();
        return Ok(());
    }

    print(&chosen, current);
    Ok(())
}

pub fn show_history(format: Format) -> Result<()> {
    let seen = history::seen();

    if format.answered_in_json(&seen) {
        return Ok(());
    }

    println!();

    if seen.is_empty() {
        println!(
            "  {}",
            "Todavía no hay historial. Se escribe la primera vez que cambia la versión."
                .style(theme::muted())
        );
        println!();
        return Ok(());
    }

    let current = env!("CARGO_PKG_VERSION");

    for entry in &seen {
        let when = if entry.at == 0 {
            "sin fecha".to_string()
        } else {
            relative_since(entry.at as i64 * 1_000)
        };

        let mark = if entry.version == current {
            format!(" {}", "(ahora)".style(theme::success()))
        } else {
            String::new()
        };

        println!(
            "  {}  {}{}",
            entry.version.style(theme::strong()),
            when.style(theme::muted()),
            mark
        );
    }

    println!();
    Ok(())
}

fn print(releases: &[Release], current: &str) {
    for release in releases {
        println!();

        let date = match &release.date {
            Some(date) => format!("  {date}"),
            None => String::new(),
        };

        let mark = if release.version == current {
            format!("  {}", "(la que estás usando)".style(theme::success()))
        } else {
            String::new()
        };

        println!(
            "  {}{}{}",
            format!("v{}", release.version).style(theme::accent()),
            date.style(theme::muted()),
            mark
        );
        println!();
        println!("{}", markdown::body(&release.body));
    }

    println!();
}

pub async fn show_platform(client: &ApiClient, args: &ChangelogArgs, format: Format) -> Result<()> {
    let answer = client.platform_changelog(&platform_path(args)).await?;
    let mut releases = answer.body.releases;

    if let Some(floor) = &args.since {
        releases = changelog::newer_than(releases, floor, |release| &release.version);
    }
    if let Some(count) = args.count {
        releases.truncate(count);
    }

    if format.answered_in_json(&PlatformChangelog {
        releases: releases.clone(),
    }) {
        return Ok(());
    }

    if releases.is_empty() {
        println!();
        println!(
            "  {}",
            "La instancia no ha publicado ninguna versión todavía.".style(theme::muted())
        );
        println!();
        return Ok(());
    }

    for release in &releases {
        println!();

        let date = match &release.date {
            Some(date) => format!("  {}", sanitise::plain(date)),
            None => String::new(),
        };
        println!(
            "  {}{}",
            format!("v{}", sanitise::plain(&release.version)).style(theme::accent()),
            date.style(theme::muted())
        );
        println!(
            "  {}",
            sanitise::plain(&release.headline).style(theme::strong())
        );
        println!();
        println!("{}", markdown::body(&platform_markdown(release)));
    }

    println!();
    Ok(())
}

pub fn platform_path(args: &ChangelogArgs) -> String {
    let base = "/api/infra/changelog";
    match (&args.release, &args.since, args.all, args.count) {
        (Some(version), _, _, _) => format!("{base}?version={}", escaped(version.trim())),
        (_, Some(_), _, _) | (_, _, true, _) => base.to_string(),
        (_, _, _, Some(count)) => format!("{base}?limit={}", count.max(1)),
        _ => format!("{base}?limit=1"),
    }
}

pub fn platform_markdown(release: &PlatformRelease) -> String {
    let mut text = String::new();

    for section in &release.sections {
        if let Some(title) = &section.title {
            text.push_str(&format!("### {}\n\n", sanitise::plain(title)));
        }
        for paragraph in &section.paragraphs {
            text.push_str(&format!("{}\n\n", sanitise::plain(paragraph)));
        }
        for entry in &section.entries {
            match &entry.title {
                Some(title) => text.push_str(&format!(
                    "- **{}**: {}\n",
                    sanitise::plain(title),
                    sanitise::plain(&entry.text)
                )),
                None => text.push_str(&format!("- {}\n", sanitise::plain(&entry.text))),
            }
        }
        if !section.entries.is_empty() {
            text.push('\n');
        }
    }

    text.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use fundaia_contract::changelog::{PlatformEntry, PlatformSection};

    fn asked() -> ChangelogArgs {
        ChangelogArgs {
            all: false,
            release: None,
            since: None,
            count: None,
            history: false,
            platform: false,
        }
    }

    fn release(version: &str) -> PlatformRelease {
        PlatformRelease {
            version: version.to_string(),
            date: Some("2026-10-19".to_string()),
            anchor: format!("v{version}"),
            headline: "Notas".to_string(),
            sections: vec![PlatformSection {
                title: Some("Novedades".to_string()),
                paragraphs: vec!["Por qué.".to_string()],
                entries: vec![
                    PlatformEntry {
                        title: Some("Notas".to_string()),
                        text: "Markdown compartido.".to_string(),
                    },
                    PlatformEntry {
                        title: None,
                        text: "Sin título.".to_string(),
                    },
                ],
            }],
        }
    }

    #[test]
    fn it_should_ask_for_the_newest_release_by_default() {
        assert_eq!(platform_path(&asked()), "/api/infra/changelog?limit=1");
    }

    #[test]
    fn it_should_ask_for_as_many_releases_as_counted() {
        let counted = ChangelogArgs {
            count: Some(5),
            ..asked()
        };
        assert_eq!(platform_path(&counted), "/api/infra/changelog?limit=5");
    }

    #[test]
    fn it_should_ask_for_every_release_with_all() {
        let all = ChangelogArgs {
            all: true,
            ..asked()
        };
        assert_eq!(platform_path(&all), "/api/infra/changelog");
    }

    #[test]
    fn it_should_ask_for_one_release_by_its_version() {
        let one = ChangelogArgs {
            release: Some("v0.144.0".to_string()),
            ..asked()
        };
        assert_eq!(
            platform_path(&one),
            "/api/infra/changelog?version=v0%2E144%2E0"
        );
    }

    #[test]
    fn it_should_keep_only_the_releases_after_a_version() {
        let kept: Vec<String> = changelog::newer_than(
            vec![release("0.144.0"), release("0.142.0"), release("0.140.0")],
            "0.142.0",
            |one| &one.version,
        )
        .into_iter()
        .map(|one| one.version)
        .collect();
        assert_eq!(kept, vec!["0.144.0".to_string()]);
    }

    #[test]
    fn it_should_write_a_release_back_as_markdown() {
        assert_eq!(
            platform_markdown(&release("0.144.0")),
            "### Novedades\n\nPor qué.\n\n- **Notas**: Markdown compartido.\n- Sin título."
        );
    }

    #[test]
    fn it_should_strip_escape_sequences_the_server_sent() {
        let mut hostile = release("0.144.0");
        hostile.sections[0].paragraphs = vec!["\u{1b}]52;c;aGk=\u{7}hola".to_string()];
        assert!(!platform_markdown(&hostile).contains('\u{1b}'));
    }
}
