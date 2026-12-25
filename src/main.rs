mod api;
mod changelog;
mod cli;
mod commands;
mod config;
mod dispatch;
mod exit;
mod fields;
mod input;
mod output;
mod render;
mod stamps;
mod tls;
mod update;
mod usage;

use std::sync::Arc;

use owo_colors::OwoColorize;

use api::foresight::Foresight;
use cli::Command;
use dispatch::{run, run_offline};
use render::theme;

const WORKERS: usize = 2;

fn main() {
    leave_quietly_when_nobody_reads();
    let _ = tls::provider().install_default();
    let arguments: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let in_json = usage::asks_for_json(&arguments) || output::asked_by_the_environment();
    let usage::Invocation { cli, words, reads } = match usage::parse(arguments) {
        Ok(invocation) => invocation,
        Err(misuse) => misuse.leave(in_json),
    };
    let format = output::chosen(cli.json, cli.fields.as_deref());
    let foresight = Arc::new(Foresight::of(words, reads));

    if cli.no_color || format.is_json() {
        owo_colors::set_override(false);
        theme::silence();
    }

    if !matches!(cli.command, Command::Completions { .. }) {
        changelog::history::record(env!("CARGO_PKG_VERSION"));
    }

    let runtime;
    let outcome = if asks_the_registry(&cli.command) {
        runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .enable_all()
            .build()
            .expect("the async runtime starts");

        runtime.block_on(async {
            let update = runs_the_daily_update(&cli.command)
                .then(|| update::UpdateCheck::start(env!("CARGO_PKG_VERSION"), format.is_json()));
            let outcome = run(cli, format, Arc::clone(&foresight)).await;
            if outcome.is_ok() {
                foresight.remember();
            }
            if let Some(update) = update {
                update.finish().await;
            }
            outcome
        })
    } else {
        run_offline(&cli.command, format)
    };

    if let Err(error) = outcome {
        if let Some(code) = exit::child_exit(&error) {
            std::process::exit(code);
        }
        let status = exit::classify(&error);

        if format.is_json() {
            output::emit_error(&error, exit::hint_for(&error, status));
            std::process::exit(status.code());
        }

        eprintln!();
        eprintln!("  {} {error}", theme::CROSS.style(theme::danger()));

        for cause in error.chain().skip(1) {
            eprintln!("    {}", cause.style(theme::muted()));
        }

        if let Some(hint) = exit::hint_for(&error, status) {
            eprintln!("    {}", hint.style(theme::muted()));
        }

        eprintln!();
        std::process::exit(status.code());
    }
}

fn leave_quietly_when_nobody_reads() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let said = panic
            .payload()
            .downcast_ref::<String>()
            .map_or("", String::as_str);
        if said.starts_with("failed printing to stdout") && said.contains("os error 32") {
            std::process::exit(0);
        }
        usual(panic);
    }));
}

fn asks_the_registry(command: &Command) -> bool {
    !matches!(
        command,
        Command::Completions { .. } | Command::Schema(_) | Command::Guide | Command::Skill { .. }
    )
}

fn runs_the_daily_update(command: &Command) -> bool {
    asks_the_registry(command) && !matches!(command, Command::Upgrade { .. })
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use cli::Cli;

    #[test]
    fn it_should_ask_the_registry_before_a_command_that_talks_to_an_instance() {
        assert!(asks_the_registry(&Command::Status));
    }

    #[test]
    fn it_should_not_ask_the_registry_to_write_a_completion_script() {
        assert!(!asks_the_registry(&Command::Completions {
            shell: clap_complete::Shell::Bash,
        }));
    }

    #[test]
    fn it_should_not_ask_the_registry_to_describe_itself() {
        assert!(!asks_the_registry(&Command::Schema(
            commands::schema::cli::SchemaArgs {
                command: Vec::new(),
                brief: false
            }
        )));
    }

    #[test]
    fn it_should_leave_the_daily_update_out_of_an_upgrade_that_only_checks() {
        let cli = Cli::try_parse_from(["fundaia", "upgrade", "--check"]).unwrap();
        assert!(!runs_the_daily_update(&cli.command));
    }

    #[test]
    fn it_should_run_the_daily_update_beside_a_command_that_talks_to_an_instance() {
        assert!(runs_the_daily_update(&Command::Status));
    }

    #[test]
    fn it_should_read_the_environment_of_a_run() {
        let cli = Cli::try_parse_from([
            "fundaia", "run", "tienda", "web", "--env", "staging", "--", "env",
        ])
        .unwrap();
        assert_eq!(cli.environment.as_deref(), Some("staging"));
    }

    #[test]
    fn it_should_read_the_environment_to_work_in_before_any_command() {
        let cli =
            Cli::try_parse_from(["fundaia", "--env", "staging", "services", "tienda"]).unwrap();
        assert_eq!(cli.environment.as_deref(), Some("staging"));
    }

    #[test]
    fn it_should_read_the_environment_to_work_in_after_the_command_too() {
        let cli = Cli::try_parse_from(["fundaia", "deploy", "tienda", "api", "--env", "staging"])
            .unwrap();
        assert_eq!(cli.environment.as_deref(), Some("staging"));
    }

    #[test]
    fn it_should_not_ask_the_registry_to_hand_over_the_guide() {
        assert!(!asks_the_registry(&Command::Guide));
    }

    #[test]
    fn it_should_read_the_name_of_a_duplicate() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "duplicate",
            "tienda",
            "api",
            "api-2",
            "--no-deploy",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Duplicate { name, no_deploy: true, .. } if name == "api-2"
        ));
    }
}
