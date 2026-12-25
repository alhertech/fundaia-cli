use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::{AgentSetup, AgentSetupPatch};
use crate::output::Format;
use crate::render::theme;

#[derive(Args)]
pub struct AgentArgs {
    pub project: String,
    pub service: String,

    /// A model from `fundaia templates`.
    #[arg(long)]
    pub model: Option<String>,

    /// low, medium, high, xhigh or max.
    #[arg(long)]
    pub effort: Option<String>,

    /// A new token from `claude setup-token`. Replaces the one it has.
    #[arg(long = "setup-token")]
    pub setup_token: Option<String>,
}

pub async fn agent(client: &ApiClient, args: AgentArgs, format: Format) -> Result<()> {
    let (_, service) = client.locate(&args.project, &args.service).await?;

    let patch = AgentSetupPatch {
        model: args.model,
        effort: args.effort,
        setup_token: args.setup_token,
    };
    let changed = !patch.is_empty();
    let setup = if changed {
        client.configure_agent(&service.id, &patch).await?
    } else {
        client.agent_setup(&service.id).await?
    };

    if format.answered_in_json(&setup) {
        return Ok(());
    }

    if changed {
        println!(
            "  {} Agente {} configurado. El contenedor se reinicia para recogerlo",
            theme::CHECK.style(theme::success()),
            service.name.style(theme::strong()),
        );
    } else {
        println!();
        println!("  {}", service.name.style(theme::strong()));
    }

    print_agent_setup(&setup);
    Ok(())
}

fn print_agent_setup(setup: &AgentSetup) {
    println!(
        "  {} {}{}",
        "modelo".style(theme::muted()),
        setup.model.style(theme::accent()),
        label_of(&setup.models, &setup.model),
    );
    println!(
        "  {} {}{}",
        "esfuerzo".style(theme::muted()),
        setup.effort.style(theme::accent()),
        label_of(&setup.efforts, &setup.effort),
    );
    println!(
        "  {} {}",
        "token".style(theme::muted()),
        credential_word(setup.credential.configured, setup.credential.sealed),
    );
}

fn label_of(options: &[crate::api::models::ClaudeOption], id: &str) -> String {
    options
        .iter()
        .find(|one| one.id == id)
        .map(|one| format!(" ({})", one.label))
        .unwrap_or_default()
}

pub fn credential_word(configured: bool, sealed: bool) -> &'static str {
    match (configured, sealed) {
        (false, _) => "ninguno, así que cada prompt fallará hasta que pegues uno",
        (true, true) => "el del servidor, sellado, que el contenedor recibe y nadie lee",
        (true, false) => "propio, configurado",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_never_print_a_token_only_whether_there_is_one() {
        assert!(!credential_word(true, false).contains("sk-ant"));
    }

    #[test]
    fn it_should_say_a_missing_token_will_fail_every_prompt() {
        assert!(credential_word(false, false).contains("fallará"));
    }

    #[test]
    fn it_should_send_nothing_about_claude_when_nothing_was_said() {
        let patch = AgentSetupPatch {
            model: None,
            effort: None,
            setup_token: None,
        };
        assert!(patch.is_empty());
    }
}
