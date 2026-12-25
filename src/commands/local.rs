use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{ResolvedVariables, WithheldVariable};
use crate::exit;
use crate::exit::ChildExit;
use crate::output::Format;
use crate::render::theme;

pub async fn run(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    command: &[String],
    print: bool,
    format: Format,
) -> Result<()> {
    let (project, service) = client.locate(project_reference, service_reference).await?;
    let resolved = client.resolved_variables(&service.id).await?;
    let environment = client.environment().unwrap_or("production").to_string();

    if print {
        return print_variables(&resolved, format);
    }

    let Some((program, arguments)) = command.split_first() else {
        return Err(exit::Refused::invalid(
            "di qué ejecutar después de `--`, por ejemplo fundaia run tienda web -- npm run dev",
        )
        .into());
    };

    if !format.is_json() {
        eprintln!(
            "  {}",
            injected_sentence(&resolved, &service.name, &environment).style(theme::muted())
        );
        warn_withheld(&resolved.withheld);
    }

    let variables = environment_of(&resolved, &project.slug, &service.slug, &environment);
    finish(spawn(program, arguments, &variables).await)
}

pub async fn shell(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (project, service) = client.locate(project_reference, service_reference).await?;
    let resolved = client.resolved_variables(&service.id).await?;
    let environment = client.environment().unwrap_or("production").to_string();
    let program = shell_program(std::env::var("SHELL").ok());

    if !format.is_json() {
        eprintln!(
            "  {}",
            injected_sentence(&resolved, &service.name, &environment).style(theme::muted())
        );
        warn_withheld(&resolved.withheld);
        eprintln!(
            "  {}",
            format!(
                "Abriendo {program}. `exit` para volver; $FUNDAIA_SHELL dice dónde estás ({}).",
                shell_label(&project.slug, &service.slug, &environment)
            )
            .style(theme::muted())
        );
    }

    let variables = environment_of(&resolved, &project.slug, &service.slug, &environment);
    finish(spawn(&program, &[], &variables).await)
}

fn finish(outcome: std::io::Result<i32>) -> Result<()> {
    match outcome {
        Ok(0) => Ok(()),
        Ok(code) => Err(ChildExit(code).into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!(
                "  {} {}",
                theme::CROSS.style(theme::danger()),
                "No se encuentra ese programa en este ordenador.".style(theme::danger())
            );
            Err(ChildExit(127).into())
        }
        Err(error) => Err(exit::Refused::invalid(format!("no se pudo arrancar ({error})")).into()),
    }
}

async fn spawn(
    program: &str,
    arguments: &[String],
    variables: &[(String, String)],
) -> std::io::Result<i32> {
    let mut child = tokio::process::Command::new(program)
        .args(arguments)
        .envs(variables.iter().map(|(key, value)| (key, value)))
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .spawn()?;

    loop {
        tokio::select! {
            status = child.wait() => return status.map(exit_code_of),
            interrupted = tokio::signal::ctrl_c() => interrupted?,
        }
    }
}

pub fn exit_code_of(status: std::process::ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    signal_code(&status).unwrap_or(1)
}

#[cfg(unix)]
fn signal_code(status: &std::process::ExitStatus) -> Option<i32> {
    use std::os::unix::process::ExitStatusExt;
    status.signal().map(|signal| 128 + signal)
}

#[cfg(not(unix))]
fn signal_code(_status: &std::process::ExitStatus) -> Option<i32> {
    None
}

pub fn environment_of(
    resolved: &ResolvedVariables,
    project: &str,
    service: &str,
    environment: &str,
) -> Vec<(String, String)> {
    let mut variables: Vec<(String, String)> = resolved
        .variables
        .iter()
        .map(|variable| (variable.key.clone(), variable.value.clone()))
        .collect();
    variables.push(("FUNDAIA_PROJECT".to_string(), project.to_string()));
    variables.push(("FUNDAIA_SERVICE".to_string(), service.to_string()));
    variables.push(("FUNDAIA_ENVIRONMENT".to_string(), environment.to_string()));
    variables.push((
        "FUNDAIA_SHELL".to_string(),
        shell_label(project, service, environment),
    ));
    variables
}

pub fn shell_label(project: &str, service: &str, environment: &str) -> String {
    format!("{project}/{service}@{environment}")
}

pub fn shell_program(shell: Option<String>) -> String {
    shell
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "sh".to_string())
}

pub fn injected_sentence(resolved: &ResolvedVariables, service: &str, environment: &str) -> String {
    let count = resolved.variables.len();
    let noun = if count == 1 { "variable" } else { "variables" };
    format!("{count} {noun} de {service} ({environment}), sin escribirlas en disco")
}

fn warn_withheld(withheld: &[WithheldVariable]) {
    for one in withheld {
        eprintln!(
            "  {} {}",
            "!".style(theme::warning()),
            withheld_line(one).style(theme::warning())
        );
    }
}

pub fn withheld_line(one: &WithheldVariable) -> String {
    format!("{} no se entrega porque {}", one.key, one.reason)
}

fn print_variables(resolved: &ResolvedVariables, format: Format) -> Result<()> {
    if format.is_json() {
        format.emit(resolved);
        return Ok(());
    }
    for variable in &resolved.variables {
        println!("{}", export_line(&variable.key, &variable.value));
    }
    warn_withheld(&resolved.withheld);
    Ok(())
}

pub fn export_line(key: &str, value: &str) -> String {
    format!("export {key}='{}'", value.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::api::models::ResolvedVariable;
    use crate::cli::{Cli, Command};

    fn resolved() -> ResolvedVariables {
        ResolvedVariables {
            variables: vec![
                ResolvedVariable {
                    key: "DATABASE_URL".to_string(),
                    value: "postgres://web:secreto@postgres:5432/tienda".to_string(),
                    secret: true,
                },
                ResolvedVariable {
                    key: "LOG_LEVEL".to_string(),
                    value: "debug".to_string(),
                    secret: false,
                },
            ],
            withheld: vec![WithheldVariable {
                key: "SIGNING_KEY".to_string(),
                reason: "está sellada".to_string(),
            }],
        }
    }

    #[test]
    fn it_should_hand_every_resolved_variable_to_the_command() {
        let variables = environment_of(&resolved(), "tienda", "web", "production");
        assert!(variables.contains(&("LOG_LEVEL".to_string(), "debug".to_string())));
    }

    #[test]
    fn it_should_leave_out_the_variables_the_platform_withheld() {
        let variables = environment_of(&resolved(), "tienda", "web", "production");
        assert!(!variables.iter().any(|(key, _)| key == "SIGNING_KEY"));
    }

    #[test]
    fn it_should_say_where_the_shell_is() {
        let variables = environment_of(&resolved(), "tienda", "web", "staging");
        assert!(variables.contains(&(
            "FUNDAIA_SHELL".to_string(),
            "tienda/web@staging".to_string()
        )));
    }

    #[test]
    fn it_should_open_the_shell_the_person_uses() {
        assert_eq!(shell_program(Some("/bin/zsh".to_string())), "/bin/zsh");
    }

    #[test]
    fn it_should_fall_back_to_sh_without_a_shell() {
        assert_eq!(shell_program(None), "sh");
    }

    #[test]
    fn it_should_fall_back_to_sh_with_an_empty_shell() {
        assert_eq!(shell_program(Some("  ".to_string())), "sh");
    }

    #[test]
    fn it_should_count_the_variables_without_showing_them() {
        assert_eq!(
            injected_sentence(&resolved(), "web", "production"),
            "2 variables de web (production), sin escribirlas en disco"
        );
    }

    #[test]
    fn it_should_say_why_a_variable_was_withheld() {
        assert_eq!(
            withheld_line(&resolved().withheld[0]),
            "SIGNING_KEY no se entrega porque está sellada"
        );
    }

    #[test]
    fn it_should_quote_a_value_for_the_shell() {
        assert_eq!(
            export_line("GREETING", "it's"),
            r"export GREETING='it'\''s'"
        );
    }

    #[cfg(unix)]
    #[test]
    fn it_should_hand_back_the_exit_code_of_the_command() {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(exit_code_of(std::process::ExitStatus::from_raw(3 << 8)), 3);
    }

    #[cfg(unix)]
    #[test]
    fn it_should_add_128_to_a_signal_that_ended_the_command() {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(exit_code_of(std::process::ExitStatus::from_raw(2)), 130);
    }

    #[test]
    fn it_should_take_a_local_command_after_the_double_dash() {
        let cli = Cli::try_parse_from([
            "fundaia", "run", "tienda", "web", "--", "npm", "run", "dev", "--port", "3000",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Run { command, .. } if command == ["npm", "run", "dev", "--port", "3000"]
        ));
    }

    #[test]
    fn it_should_refuse_a_run_with_nothing_to_run() {
        assert!(Cli::try_parse_from(["fundaia", "run", "tienda", "web"]).is_err());
    }

    #[test]
    fn it_should_print_the_variables_without_a_command() {
        assert!(Cli::try_parse_from(["fundaia", "run", "tienda", "web", "--print"]).is_ok());
    }
}
