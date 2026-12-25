use clap::Args;

#[derive(Args)]
pub struct AskArgs {
    /// The question, quoted for the shell.
    #[arg(required_unless_present = "list")]
    pub question: Option<String>,

    /// The project it is about, by its id, slug or name.
    #[arg(long)]
    pub project: Option<String>,

    /// The service it is about, within --project.
    #[arg(long, requires = "project")]
    pub service: Option<String>,

    /// Carry on an earlier conversation, by its id as `ask --list` shows it.
    #[arg(long, conflicts_with_all = ["project", "service"])]
    pub conversation: Option<String>,

    /// List your conversations instead of asking.
    #[arg(long, conflicts_with_all = ["question", "conversation"])]
    pub list: bool,
}

#[derive(Args)]
pub struct SearchArgs {
    /// What to look for, such as a name, a slug, a host, a commit sha prefix, a
    /// variable name or a word of a commit message.
    pub query: String,

    /// Only these kinds, repeated or comma separated, among project, service,
    /// environment, deployment, domain, variable, monitor, workflow-run and
    /// doc.
    #[arg(long, value_delimiter = ',')]
    pub kind: Vec<String>,

    /// Results per kind, 5 by default and up to 20.
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..=20))]
    pub limit: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_parse_a_question_about_a_service() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "ask",
            "¿por qué falla?",
            "--project",
            "tienda",
            "--service",
            "api",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Ask(AskArgs { service: Some(ref service), .. }) if service == "api"
        ));
    }

    #[test]
    fn it_should_refuse_a_service_without_its_project() {
        assert!(Cli::try_parse_from(["fundaia", "ask", "hola", "--service", "api"]).is_err());
    }

    #[test]
    fn it_should_list_conversations_without_a_question() {
        assert!(Cli::try_parse_from(["fundaia", "ask", "--list"]).is_ok());
    }

    #[test]
    fn it_should_refuse_a_question_missing_without_list() {
        assert!(Cli::try_parse_from(["fundaia", "ask"]).is_err());
    }

    #[test]
    fn it_should_read_search_kinds_separated_by_commas() {
        let cli =
            Cli::try_parse_from(["fundaia", "search", "api", "--kind", "service,doc"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Search(SearchArgs { ref kind, .. }) if kind == &["service".to_owned(), "doc".to_owned()]
        ));
    }

    #[test]
    fn it_should_refuse_more_than_twenty_results_per_kind() {
        assert!(Cli::try_parse_from(["fundaia", "search", "api", "--limit", "50"]).is_err());
    }
}
