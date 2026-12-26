use std::ffi::{OsStr, OsString};

use clap::error::{ContextKind, ContextValue, ErrorKind};
use clap::{Arg, ArgAction, Command, CommandFactory, FromArgMatches};
use serde_json::{Map, Value};

use crate::cli::Cli;
use crate::commands::schema::effect_of;

pub const EXIT: i32 = 2;
pub const MEANING: &str =
    "The arguments did not parse. `suggestion`, when it is there, is the whole command corrected.";
pub const HINT: &str = "`fundaia schema <comando>` trae sus argumentos.";

const DEFAULT_CHILDREN: [&str; 2] = ["list", "show"];
const MASK: &str = "OCULTO";
const SECRET_PLACES: [&str; 4] = ["value", "token", "secret", "password"];
const SENSITIVE: [&str; 5] = ["token", "secret", "password", "key", "endpoint"];
const SPOKEN_AS: &[(&str, &str)] = &[
    ("--environment", "--env"),
    ("--lines", "--tail"),
    ("--limit", "--tail"),
    ("--tail", "--limit"),
    ("--since", "--hours"),
    ("--stage", "--step"),
    ("--number", "--deployment"),
    ("--message", "--body"),
];
const SPOKEN_AS_POSITIONAL: [&str; 4] = ["--project", "--service", "--text", "--id"];

const MONITORS_WITH_AN_ADDRESS: [&str; 2] = ["monitors add", "monitors edit"];
const INSTANCE_IN_PLACE_OF_ADDRESS: &str =
    "--url es la instancia de Fundaia y va antes de `monitors`. La dirección que se vigila va en --endpoint";

pub struct Invocation {
    pub cli: Cli,
    pub words: Vec<String>,
    pub reads: bool,
}

pub struct Misuse {
    error: clap::Error,
    path: String,
    usage: String,
    valid: Vec<String>,
    suggestion: Option<String>,
}

pub fn parse(arguments: Vec<OsString>) -> Result<Invocation, Box<Misuse>> {
    let mut root = Cli::command();
    let error = match read(&mut root, &arguments) {
        Ok(invocation) => return Ok(invocation),
        Err(error) => error,
    };
    let words = spoken(&arguments);
    let Some(words) = words.filter(|_| is_a_misuse(&error)) else {
        return Err(Box::new(Misuse::plain(error)));
    };

    let trail = Trail::of(&root, &words);
    let suggested = suggested_by(&error);
    if suggested.is_empty() {
        if let Some(whole) = trail.with_default_child(&words) {
            if let Ok(invocation) = read(&mut root, &whole) {
                return Ok(invocation);
            }
        }
    }

    let suggestion = corrections(&error, &words, &suggested, &trail)
        .into_iter()
        .find(|candidate| read(&mut root, candidate).is_ok())
        .map(|candidate| shown(&root, &candidate));
    Err(Box::new(Misuse {
        usage: trail.usage,
        valid: valid_in(&error, trail.children),
        path: trail.path.join(" "),
        suggestion,
        error,
    }))
}

impl Misuse {
    fn plain(error: clap::Error) -> Self {
        Self {
            error,
            path: String::new(),
            usage: String::new(),
            valid: Vec::new(),
            suggestion: None,
        }
    }

    pub fn leave(self, in_json: bool) -> ! {
        if !is_a_misuse(&self.error) {
            self.error.exit();
        }
        if in_json {
            eprintln!("{}", self.described());
            std::process::exit(EXIT);
        }
        drop(self.error.print());
        if let Some(suggestion) = &self.suggestion {
            eprintln!("\n  Prueba con `{suggestion}`");
        }
        std::process::exit(EXIT);
    }

    fn described(&self) -> Value {
        let mut body = Map::from_iter([
            ("code".to_owned(), "usage".into()),
            ("message".to_owned(), self.message().into()),
            ("exit".to_owned(), EXIT.into()),
            ("retryable".to_owned(), false.into()),
        ]);
        if !self.usage.is_empty() {
            body.insert("usage".into(), self.usage.clone().into());
        }
        if !self.valid.is_empty() {
            body.insert("valid".into(), self.valid.clone().into());
        }
        let agrees = |word: &String| {
            self.suggestion.as_ref().is_none_or(|line| {
                line.split([' ', '='])
                    .any(|part| word.split([' ', '=']).next() == Some(part))
            })
        };
        if let Some(word) = suggested_by(&self.error).into_iter().find(agrees) {
            body.insert("did_you_mean".into(), word.into());
        }
        if let Some(suggestion) = &self.suggestion {
            body.insert("suggestion".into(), suggestion.clone().into());
        }
        body.insert(
            "hint".into(),
            if self.path.is_empty() {
                "`fundaia schema --brief` lista los comandos.".to_owned()
            } else {
                format!("`fundaia schema {}` trae sus argumentos.", self.path)
            }
            .into(),
        );
        Value::Object(Map::from_iter([("error".to_owned(), Value::Object(body))]))
    }

    fn message(&self) -> String {
        if self.error.kind() == ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand {
            return if self.path.is_empty() {
                "falta el comando".to_owned()
            } else {
                format!("a `fundaia {}` le faltan argumentos", self.path)
            };
        }
        let text = self.error.to_string();
        let first = text.split("\n\n").next().unwrap_or_default();
        first
            .trim_start_matches("error: ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn read<Word>(root: &mut Command, arguments: &[Word]) -> Result<Invocation, clap::Error>
where
    Word: AsRef<OsStr>,
{
    let matches = root.try_get_matches_from_mut(arguments.iter().map(AsRef::as_ref))?;
    let cli = Cli::from_arg_matches(&matches)?;
    let mut path = Vec::new();
    let mut current = &matches;
    while let Some((name, below)) = current.subcommand() {
        path.push(name.to_owned());
        current = below;
    }
    let words: Vec<String> = arguments
        .iter()
        .map(|word| word.as_ref().to_string_lossy().into_owned())
        .collect();
    let path = path.join(" ");
    if takes_the_instance_for_an_address(root, &path, &words) {
        return Err(root.error(ErrorKind::ArgumentConflict, INSTANCE_IN_PLACE_OF_ADDRESS));
    }
    Ok(Invocation {
        cli,
        words: without_globals(root, &words),
        reads: effect_of(&path) == "reads",
    })
}

fn takes_the_instance_for_an_address(root: &Command, path: &str, words: &[String]) -> bool {
    MONITORS_WITH_AN_ADDRESS.contains(&path)
        && words[Trail::of(root, words).stop..]
            .iter()
            .take_while(|word| *word != "--")
            .any(|word| word == "--url" || word.starts_with("--url="))
}

fn is_a_misuse(error: &clap::Error) -> bool {
    error.use_stderr()
}

fn spoken(arguments: &[OsString]) -> Option<Vec<String>> {
    arguments
        .iter()
        .map(|word| word.to_str().map(str::to_owned))
        .collect()
}

pub fn asks_for_json(arguments: &[OsString]) -> bool {
    arguments
        .iter()
        .skip(1)
        .take_while(|word| *word != "--")
        .filter_map(|word| word.to_str())
        .any(|word| word == "--json" || word == "--fields" || word.starts_with("--fields="))
}

struct Trail {
    path: Vec<String>,
    usage: String,
    children: Vec<String>,
    stop: usize,
}

impl Trail {
    fn of(root: &Command, words: &[String]) -> Self {
        let mut current = root;
        let mut path = Vec::new();
        let mut at = 1;
        while at < words.len() {
            let word = &words[at];
            if word == "--" {
                break;
            }
            if word.starts_with('-') {
                at += span_of(&[current, root], word);
                continue;
            }
            let Some(child) = current.find_subcommand(word) else {
                break;
            };
            path.push(child.get_name().to_owned());
            current = child;
            at += 1;
        }
        Self {
            usage: usage_of(current),
            children: current
                .get_subcommands()
                .map(|child| child.get_name().to_owned())
                .filter(|name| name != "help")
                .collect(),
            stop: at.min(words.len()),
            path,
        }
    }

    fn with_default_child(&self, words: &[String]) -> Option<Vec<String>> {
        if self.path.is_empty() {
            return None;
        }
        let child = DEFAULT_CHILDREN.into_iter().find(|name| {
            self.children.iter().any(|child| child == name)
                && effect_of(&format!("{} {name}", self.path.join(" "))) == "reads"
        })?;
        let mut whole = words.to_vec();
        whole.insert(self.stop, child.to_owned());
        Some(whole)
    }
}

fn usage_of(command: &Command) -> String {
    let text = command.clone().render_usage().to_string();
    text.trim_start_matches("Usage:")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn span_of(commands: &[&Command], word: &str) -> usize {
    if word.contains('=') {
        return 1;
    }
    let takes_a_value = commands
        .iter()
        .flat_map(|command| command.get_arguments())
        .find(|argument| goes_by(argument, word))
        .is_some_and(|argument| {
            matches!(argument.get_action(), ArgAction::Set | ArgAction::Append)
        });
    1 + usize::from(takes_a_value)
}

fn goes_by(argument: &Arg, name: &str) -> bool {
    name.strip_prefix("--").map_or_else(
        || {
            argument
                .get_short()
                .is_some_and(|short| name == format!("-{short}"))
        },
        |long| argument.get_long() == Some(long),
    )
}

fn without_globals(root: &Command, words: &[String]) -> Vec<String> {
    let mut kept = Vec::with_capacity(words.len());
    let mut at = 1;
    while at < words.len() {
        let word = &words[at];
        let name = word.split_once('=').map_or(word.as_str(), |(name, _)| name);
        let is_global = root.get_arguments().any(|argument| goes_by(argument, name));
        if is_global {
            at += span_of(&[root], word);
        } else {
            kept.push(word.clone());
            at += 1;
        }
    }
    kept
}

fn suggested_by(error: &clap::Error) -> Vec<String> {
    [
        ContextKind::SuggestedSubcommand,
        ContextKind::SuggestedArg,
        ContextKind::SuggestedValue,
    ]
    .into_iter()
    .flat_map(|kind| words_in(error, kind).into_iter().rev())
    .collect()
}

fn words_in(error: &clap::Error, kind: ContextKind) -> Vec<String> {
    match error.get(kind) {
        Some(ContextValue::String(word)) => vec![word.clone()],
        Some(ContextValue::Strings(words)) => words.clone(),
        _ => Vec::new(),
    }
}

fn valid_in(error: &clap::Error, children: Vec<String>) -> Vec<String> {
    let values = words_in(error, ContextKind::ValidValue);
    if !values.is_empty() {
        return values;
    }
    match error.kind() {
        ErrorKind::InvalidSubcommand
        | ErrorKind::MissingSubcommand
        | ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => children,
        _ => Vec::new(),
    }
}

fn corrections(
    error: &clap::Error,
    words: &[String],
    suggested: &[String],
    trail: &Trail,
) -> Vec<Vec<String>> {
    let mut candidates = Vec::new();
    let wrong = [
        ContextKind::InvalidSubcommand,
        ContextKind::InvalidValue,
        ContextKind::InvalidArg,
    ]
    .into_iter()
    .flat_map(|kind| words_in(error, kind));

    for wrong in wrong {
        let bare = wrong.split([' ', '=']).next().unwrap_or_default();
        let Some(at) = words
            .iter()
            .position(|word| word == bare || word.split('=').next() == Some(bare))
        else {
            continue;
        };
        let renamed = |name: &str| {
            let mut whole = words.to_vec();
            whole[at] = words[at].replacen(bare, name, 1);
            whole
        };
        candidates.extend(
            SPOKEN_AS
                .iter()
                .filter(|(spoken, _)| *spoken == bare)
                .map(|(_, name)| renamed(name)),
        );
        candidates.extend(
            suggested
                .iter()
                .filter_map(|name| name.split([' ', '=']).next())
                .map(renamed),
        );
    }
    candidates.push(with_values_in_place(words));
    candidates.push(with_the_pair_apart(words));
    candidates.extend(trail.with_default_child(words));
    candidates
}

fn with_values_in_place(words: &[String]) -> Vec<String> {
    words
        .iter()
        .filter_map(|word| {
            let (name, value) = word
                .split_once('=')
                .map_or((word.as_str(), None), |(name, value)| (name, Some(value)));
            if SPOKEN_AS_POSITIONAL.contains(&name) {
                value.map(str::to_owned)
            } else {
                Some(word.clone())
            }
        })
        .collect()
}

fn shown(root: &Command, words: &[String]) -> String {
    let hidden = hidden_in(root, words);
    let mut line = vec!["fundaia".to_owned()];
    line.extend(words.iter().enumerate().skip(1).map(|(at, word)| {
        if hidden.contains(&at) {
            return MASK.to_owned();
        }
        match word.split_once('=') {
            Some((name, _)) if !name.starts_with("--") || is_sensitive(name) => {
                format!("{name}={MASK}")
            }
            _ => quoted(word),
        }
    }));
    line.join(" ")
}

fn with_the_pair_apart(words: &[String]) -> Vec<String> {
    words
        .iter()
        .flat_map(|word| match word.split_once('=') {
            Some((key, value)) if !key.starts_with('-') => vec![key.to_owned(), value.to_owned()],
            _ => vec![word.clone()],
        })
        .collect()
}

fn hidden_in(root: &Command, words: &[String]) -> Vec<usize> {
    let mut command = root;
    let mut positionals = 0;
    let mut hidden = Vec::new();
    let mut at = 1;
    while at < words.len() {
        let word = &words[at];
        if word.starts_with('-') {
            let span = span_of(&[command, root], word);
            if is_sensitive(word) {
                hidden.extend(at + 1..at + span);
            }
            at += span;
            continue;
        }
        if let Some(child) = command.find_subcommand(word).filter(|_| positionals == 0) {
            command = child;
        } else {
            let holds_a_value = command
                .get_positionals()
                .nth(positionals)
                .is_some_and(|argument| SECRET_PLACES.contains(&argument.get_id().as_str()));
            if holds_a_value {
                hidden.push(at);
            }
            positionals += 1;
        }
        at += 1;
    }
    hidden
}

fn is_sensitive(flag: &str) -> bool {
    SENSITIVE.iter().any(|word| flag.contains(word))
}

pub fn quoted(word: &str) -> String {
    let is_plain = !word.is_empty()
        && word
            .chars()
            .all(|letter| letter.is_alphanumeric() || "-_./:=,@%+".contains(letter));
    if is_plain {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', r"'\''"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(line: &str) -> Vec<OsString> {
        line.split(' ').map(OsString::from).collect()
    }

    fn refused(line: &str) -> Value {
        parse(typed(line))
            .err()
            .map(|misuse| misuse.described()["error"].clone())
            .unwrap_or_default()
    }

    fn read_as(line: &str) -> Vec<String> {
        parse(typed(line))
            .map(|invocation| invocation.words)
            .unwrap_or_default()
    }

    #[test]
    fn it_should_correct_a_command_that_is_almost_right() {
        assert_eq!(
            refused("fundaia servics tienda")["suggestion"],
            "fundaia services tienda"
        );
    }

    #[test]
    fn it_should_correct_a_flag_another_command_calls_differently() {
        assert_eq!(
            refused("fundaia logs tienda api --lines 20")["suggestion"],
            "fundaia logs tienda api --tail 20"
        );
    }

    #[test]
    fn it_should_put_in_place_what_was_passed_as_an_option() {
        assert_eq!(
            refused("fundaia diagnose --project tienda --service api")["suggestion"],
            "fundaia diagnose tienda api"
        );
    }

    #[test]
    fn it_should_never_repeat_the_token_in_what_it_suggests() {
        assert_eq!(
            refused("fundaia --token fdi_secreto servics tienda")["suggestion"],
            "fundaia --token OCULTO services tienda"
        );
    }

    #[test]
    fn it_should_never_repeat_the_value_of_a_variable_in_what_it_suggests() {
        assert_eq!(
            refused("fundaia variables sett tienda api CLAVE secreta")["suggestion"],
            "fundaia variables set tienda api CLAVE OCULTO"
        );
    }

    #[test]
    fn it_should_not_name_a_flag_its_own_suggestion_does_not_use() {
        assert_eq!(
            refused("fundaia logs tienda api --lines 20")["did_you_mean"],
            serde_json::Value::Null
        );
    }

    #[test]
    fn it_should_take_apart_a_variable_written_as_a_pair() {
        assert_eq!(
            refused("fundaia variables set tienda api CLAVE=secreta")["suggestion"],
            "fundaia variables set tienda api CLAVE OCULTO"
        );
    }

    #[test]
    fn it_should_name_the_subcommands_a_group_takes() {
        assert_eq!(
            refused("fundaia canvas borrar tienda x y")["valid"],
            serde_json::json!(["show", "move", "arrange"])
        );
    }

    #[test]
    fn it_should_leave_two_for_what_does_not_parse() {
        assert_eq!(refused("fundaia logs")["exit"], 2);
    }

    #[test]
    fn it_should_say_how_the_command_is_used() {
        assert_eq!(
            refused("fundaia service tienda")["usage"],
            "fundaia service [OPTIONS] <PROJECT> <SERVICE>"
        );
    }

    #[test]
    fn it_should_read_a_group_followed_by_a_project_as_its_list() {
        assert_eq!(
            read_as("fundaia variables tienda api"),
            ["variables", "list", "tienda", "api"]
        );
    }

    #[test]
    fn it_should_read_the_canvas_of_a_project_without_saying_show() {
        assert_eq!(
            read_as("fundaia canvas tienda"),
            ["canvas", "show", "tienda"]
        );
    }

    #[test]
    fn it_should_keep_the_global_options_out_of_what_it_remembers() {
        assert_eq!(
            read_as("fundaia --token fdi_x services --json --env=staging tienda"),
            ["services", "tienda"]
        );
    }

    #[test]
    fn it_should_know_that_the_services_of_a_project_are_a_read() {
        assert!(parse(typed("fundaia services tienda")).is_ok_and(|invocation| invocation.reads));
    }

    #[test]
    fn it_should_refuse_the_instance_where_a_monitor_takes_its_address() {
        assert!(parse(typed(
            "fundaia monitors add tienda --url https://status.example.test"
        ))
        .is_err());
    }

    #[test]
    fn it_should_read_the_instance_before_a_monitor() {
        let line = "fundaia --url https://fundaia.example.test monitors edit tienda web --name api";
        assert!(parse(typed(line)).is_ok());
    }

    #[test]
    fn it_should_keep_the_global_options_apart_from_what_a_command_takes() {
        let root = Cli::command();
        let globals: Vec<&str> = root
            .get_arguments()
            .filter(|argument| argument.is_global_set())
            .map(|argument| argument.get_id().as_str())
            .collect();
        let mut shared = Vec::new();
        let mut waiting: Vec<(String, &Command)> = vec![(String::new(), &root)];
        while let Some((path, command)) = waiting.pop() {
            for child in command.get_subcommands() {
                let here = format!("{path} {}", child.get_name());
                shared.extend(
                    child
                        .get_arguments()
                        .map(|argument| argument.get_id().as_str())
                        .filter(|name| globals.contains(name))
                        .map(|name| format!("{} {name}", here.trim())),
                );
                waiting.push((here, child));
            }
        }
        shared.sort();
        assert_eq!(shared, ["login url", "logout profile"]);
    }

    #[test]
    fn it_should_know_that_deploying_is_not_a_read() {
        assert!(parse(typed("fundaia deploy tienda api")).is_ok_and(|invocation| !invocation.reads));
    }

    #[test]
    fn it_should_hear_that_json_was_asked_for_before_the_arguments_parse() {
        assert!(asks_for_json(&typed("fundaia logz --json")));
    }

    #[test]
    fn it_should_quote_a_name_with_a_space() {
        assert_eq!(quoted("Mi tienda"), "'Mi tienda'");
    }
}
