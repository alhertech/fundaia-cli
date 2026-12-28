use clap::{Arg, ArgAction, Command};
use owo_colors::OwoColorize;
use serde::Serialize;

use crate::exit::{Exit, Refused};
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::theme;
use crate::usage;

pub mod cli;

#[derive(Serialize)]
struct Schema {
    tool: &'static str,
    version: &'static str,
    about: String,
    json: JsonContract,
    effects: Vec<Effect>,
    exits: Vec<ExitClass>,
    globals: Vec<Argument>,
    commands: Vec<CommandEntry>,
}

#[derive(Serialize)]
struct Index {
    tool: &'static str,
    version: &'static str,
    more: &'static str,
    commands: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    usage: String,
    about: String,
    effect: &'static str,
}

#[derive(Serialize)]
struct Part {
    tool: &'static str,
    version: &'static str,
    globals: Vec<String>,
    commands: Vec<CommandEntry>,
}

#[derive(Serialize)]
struct JsonContract {
    flag: &'static str,
    environment: &'static str,
    answers: &'static str,
    failures: &'static str,
}

#[derive(Serialize)]
struct Effect {
    name: &'static str,
    means: &'static str,
}

#[derive(Serialize)]
struct ExitClass {
    code: i32,
    name: &'static str,
    means: &'static str,
    retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<&'static str>,
}

#[derive(Serialize)]
struct CommandEntry {
    path: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    aliases: Vec<String>,
    about: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    effect: &'static str,
    arguments: Vec<Argument>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    subcommands: Vec<String>,
}

#[derive(Serialize)]
struct Argument {
    name: String,
    kind: &'static str,
    required: bool,
    many: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    long: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    short: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    environment: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    help: Option<String>,
}

const ONLY_IN_GLOBALS: &str = "fields";

const EFFECTS: &[(&str, &str)] = &[
    (
        "local",
        "Touches this machine and nothing else. No instance, no token, no network.",
    ),
    ("reads", "Asks the instance something and changes nothing."),
    (
        "writes",
        "Adds or replaces something. Calling it twice is the same as calling it once.",
    ),
    (
        "starts",
        "Sets something running. Calling it twice is two of them: deploying twice is two deployments.",
    ),
    (
        "destroys",
        "Removes or overwrites something. Takes --confirm <name>, and calling it again will not undo it.",
    ),
];

const EFFECT_OF: &[(&str, &str)] = &[
    ("login", "local"),
    ("logout", "local"),
    ("profiles", "local"),
    ("use", "local"),
    ("upgrade", "local"),
    ("changelog", "reads"),
    ("completions", "local"),
    ("schema", "local"),
    ("guide", "local"),
    ("skill", "local"),
    ("skill show", "local"),
    ("skill install", "local"),
    ("skill path", "local"),
    ("whoami", "reads"),
    ("status", "reads"),
    ("projects", "reads"),
    ("envs", "reads"),
    ("env", "reads"),
    ("webhooks", "reads"),
    ("webhook", "reads"),
    ("analytics", "reads"),
    ("site", "reads"),
    ("site analytics", "reads"),
    ("site exclude", "destroys"),
    ("drains", "reads"),
    ("hooks", "reads"),
    ("replicas", "reads"),
    ("hooks list", "reads"),
    ("hooks add", "writes"),
    ("bulk", "starts"),
    ("services", "reads"),
    ("service", "reads"),
    ("canvas", "reads"),
    ("canvas show", "reads"),
    ("templates", "reads"),
    ("templates show", "reads"),
    ("deploy-link", "reads"),
    ("uploads", "reads"),
    ("history", "reads"),
    ("commit", "reads"),
    ("activity", "reads"),
    ("sign-ins", "reads"),
    ("sessions", "reads"),
    ("account", "reads"),
    ("account delete", "reads"),
    ("account notices", "reads"),
    ("account notices set", "writes"),
    ("account notices clear", "writes"),
    ("github", "reads"),
    ("github status", "reads"),
    ("watch", "reads"),
    ("logs", "reads"),
    ("requests", "reads"),
    ("incidents", "reads"),
    ("workflows", "reads"),
    ("workflows list", "reads"),
    ("workflows runs", "reads"),
    ("workflows show", "reads"),
    ("workflows logs", "reads"),
    ("workflows artifact", "reads"),
    ("workflows run", "starts"),
    ("workflows rerun", "starts"),
    ("workflows cancel", "writes"),
    ("approvals", "reads"),
    ("autofix", "reads"),
    ("metrics", "reads"),
    ("consumption", "reads"),
    ("agent-activity", "reads"),
    ("variables", "reads"),
    ("variables list", "reads"),
    ("shared", "reads"),
    ("shared list", "reads"),
    ("previews", "writes"),
    ("deployments", "reads"),
    ("status-page", "writes"),
    ("costs", "reads"),
    ("budget", "writes"),
    ("savings", "destroys"),
    ("digest", "reads"),
    ("digest preview", "reads"),
    ("digest send", "starts"),
    ("digest on", "writes"),
    ("digest off", "writes"),
    ("status-page incident", "reads"),
    ("status-page incident list", "reads"),
    ("status-page incident open", "writes"),
    ("status-page incident update", "writes"),
    ("status-page incident resolve", "writes"),
    ("status-page incident rm", "destroys"),
    ("status-page maintenance", "reads"),
    ("status-page maintenance list", "reads"),
    ("status-page maintenance add", "writes"),
    ("status-page maintenance cancel", "writes"),
    ("platform-status", "reads"),
    ("platform-status incident", "reads"),
    ("platform-status incident list", "reads"),
    ("platform-status incident open", "writes"),
    ("platform-status incident update", "writes"),
    ("platform-status incident resolve", "writes"),
    ("platform-status incident rm", "destroys"),
    ("platform-status maintenance", "reads"),
    ("platform-status maintenance list", "reads"),
    ("platform-status maintenance add", "writes"),
    ("platform-status maintenance edit", "writes"),
    ("platform-status maintenance cancel", "writes"),
    ("workspace 2fa", "writes"),
    ("import", "starts"),
    ("stack", "reads"),
    ("stack list", "reads"),
    ("stack add", "starts"),
    ("stack new", "starts"),
    ("duplicate", "starts"),
    ("pull", "starts"),
    ("tasks", "reads"),
    ("tasks list", "reads"),
    ("tasks add", "destroys"),
    ("tasks edit", "destroys"),
    ("tasks rm", "destroys"),
    ("tasks run", "destroys"),
    ("tasks runs", "reads"),
    ("files", "reads"),
    ("files ls", "reads"),
    ("files cat", "reads"),
    ("files get", "reads"),
    ("data", "reads"),
    ("data tables", "reads"),
    ("data query", "reads"),
    ("capacity", "reads"),
    ("capabilities", "reads"),
    ("connectable", "reads"),
    ("volumes", "reads"),
    ("volumes list", "reads"),
    ("domains", "reads"),
    ("domains list", "reads"),
    ("dns", "reads"),
    ("dns providers", "reads"),
    ("dns detect", "reads"),
    ("dns connections", "reads"),
    ("backups", "reads"),
    ("backups list", "reads"),
    ("backups show", "reads"),
    ("backups restores", "reads"),
    ("backups platform", "reads"),
    ("backups download", "reads"),
    ("backups export", "reads"),
    ("database", "reads"),
    ("database updates", "reads"),
    ("database show", "reads"),
    ("access", "reads"),
    ("access status", "reads"),
    ("recipe", "reads"),
    ("recipe show", "reads"),
    ("config", "reads"),
    ("config show", "reads"),
    ("workspace", "reads"),
    ("workspace list", "reads"),
    ("workspace members", "reads"),
    ("workspace credits", "reads"),
    ("workspace billing", "reads"),
    ("plans", "reads"),
    ("plans custom", "reads"),
    ("plans custom list", "reads"),
    ("plans custom create", "writes"),
    ("plans custom update", "writes"),
    ("plans custom renew", "writes"),
    ("plans custom archive", "writes"),
    ("billing", "reads"),
    ("billing invoices", "reads"),
    ("billing invoice", "reads"),
    ("billing invoice email", "writes"),
    ("billing details", "reads"),
    ("billing details set", "writes"),
    ("billing details link", "writes"),
    ("billing ledger", "writes"),
    ("legal-notices", "reads"),
    ("legal-notices list", "reads"),
    ("legal-notices show", "reads"),
    ("legal-notices create", "writes"),
    ("legal-notices update", "writes"),
    ("legal-notices rm", "destroys"),
    ("legal-notices recipients", "reads"),
    ("legal-notices preview", "reads"),
    ("legal-notices test", "starts"),
    ("legal-notices send", "starts"),
    ("legal-notices record", "writes"),
    ("legal-notices retry", "starts"),
    ("legal-notices schedule", "writes"),
    ("legal-notices reschedule", "writes"),
    ("legal-notices unschedule", "writes"),
    ("legal-notices scheduled", "reads"),
    ("workspace closure", "reads"),
    ("project", "reads"),
    ("project deletion", "reads"),
    ("attention", "reads"),
    ("health", "reads"),
    ("diagnose", "reads"),
    ("variables audit", "reads"),
    ("grep", "reads"),
    ("deps", "reads"),
    ("export", "reads"),
    ("compare", "reads"),
    ("probe", "reads"),
    ("workflows stats", "reads"),
    ("workflows wait", "reads"),
    ("security", "reads"),
    ("security show", "reads"),
    ("security list", "reads"),
    ("agent", "writes"),
    ("rename", "writes"),
    ("settings", "writes"),
    ("expose", "writes"),
    ("maintenance", "writes"),
    ("protect", "writes"),
    ("allow", "writes"),
    ("ratelimit", "writes"),
    ("encrypt", "writes"),
    ("connect", "writes"),
    ("disconnect", "writes"),
    ("incident", "writes"),
    ("reject", "writes"),
    ("canvas move", "writes"),
    ("canvas arrange", "writes"),
    ("variables set", "writes"),
    ("shared set", "writes"),
    ("variables import", "writes"),
    ("variables seal", "writes"),
    ("volumes add", "writes"),
    ("volumes resize", "writes"),
    ("domains add", "writes"),
    ("domains verify", "writes"),
    ("domains automate", "writes"),
    ("dns connect", "writes"),
    ("backups schedule", "writes"),
    ("backups keep", "writes"),
    ("workspace reopen", "writes"),
    ("backups unkeep", "writes"),
    ("access request", "writes"),
    ("recipe edit", "writes"),
    ("config edit", "writes"),
    ("wake", "writes"),
    ("issue", "writes"),
    ("project new", "writes"),
    ("project rename", "writes"),
    ("env rename", "writes"),
    ("env server", "reads"),
    ("servers", "reads"),
    ("servers list", "reads"),
    ("servers show", "reads"),
    ("servers add", "writes"),
    ("servers cordon", "writes"),
    ("servers uncordon", "writes"),
    ("servers failover", "writes"),
    ("env expire", "writes"),
    ("env diff", "reads"),
    ("webhook add", "writes"),
    ("drains add", "writes"),
    ("drains set", "writes"),
    ("project star", "writes"),
    ("project picture", "writes"),
    ("project notes", "writes"),
    ("project unstar", "writes"),
    ("webhook set", "writes"),
    ("project move", "writes"),
    ("workspace invite", "writes"),
    ("new", "starts"),
    ("env new", "starts"),
    ("env copy", "starts"),
    ("env move", "starts"),
    ("servers drain", "starts"),
    ("env promote", "starts"),
    ("webhook test", "starts"),
    ("drains test", "starts"),
    ("up", "starts"),
    ("deploy", "starts"),
    ("redeploy", "starts"),
    ("rollback", "starts"),
    ("cancel", "starts"),
    ("stop", "starts"),
    ("approve", "starts"),
    ("fix", "starts"),
    ("fix deployment", "starts"),
    ("security scan", "starts"),
    ("backups new", "starts"),
    ("backups prepare", "starts"),
    ("database upgrade", "starts"),
    ("database rollback", "starts"),
    ("database pooler", "starts"),
    ("delete", "destroys"),
    ("exec", "destroys"),
    ("run", "starts"),
    ("shell", "starts"),
    ("project delete", "destroys"),
    ("env rm", "destroys"),
    ("servers rm", "destroys"),
    ("env copy-data", "destroys"),
    ("webhook rm", "destroys"),
    ("drains rm", "destroys"),
    ("hooks rm", "destroys"),
    ("unprotect", "destroys"),
    ("variables unset", "destroys"),
    ("shared unset", "destroys"),
    ("data run", "destroys"),
    ("volumes remove", "destroys"),
    ("domains remove", "destroys"),
    ("dns disconnect", "destroys"),
    ("backups restore", "destroys"),
    ("backups rollback", "destroys"),
    ("backups remove", "destroys"),
    ("sessions revoke", "destroys"),
    ("workspace revoke", "destroys"),
    ("workspace remove", "destroys"),
    ("workspace close", "destroys"),
    ("workspace withdraw", "destroys"),
    ("servers label", "writes"),
    ("env require", "writes"),
    ("servers metrics", "reads"),
    ("servers bootstrap", "reads"),
    ("servers test", "reads"),
    ("servers rebalance", "starts"),
    ("ask", "starts"),
    ("search", "reads"),
    ("monitors", "reads"),
    ("monitors list", "reads"),
    ("monitors show", "reads"),
    ("monitors add", "writes"),
    ("monitors edit", "writes"),
    ("monitors pause", "writes"),
    ("monitors resume", "writes"),
    ("monitors rm", "destroys"),
    ("forum", "reads"),
    ("forum show", "reads"),
    ("forum post", "writes"),
    ("forum reply", "writes"),
    ("forum vote", "writes"),
    ("forum solve", "writes"),
    ("forum moderate", "writes"),
    ("chat", "reads"),
    ("chat inbox", "reads"),
    ("chat channels", "reads"),
    ("chat read", "reads"),
    ("chat search", "reads"),
    ("chat send", "writes"),
    ("chat edit", "writes"),
    ("chat react", "writes"),
    ("chat pin", "writes"),
    ("chat channel-add", "writes"),
    ("chat channel-edit", "writes"),
    ("chat delete", "destroys"),
    ("board", "reads"),
    ("board show", "reads"),
    ("board archived", "reads"),
    ("board add", "writes"),
    ("board move", "writes"),
    ("board edit", "writes"),
    ("board archive", "writes"),
    ("board restore", "writes"),
    ("board comment", "writes"),
    ("email", "reads"),
    ("email send", "starts"),
    ("email list", "reads"),
    ("email show", "reads"),
    ("email attachment", "reads"),
    ("email cancel", "writes"),
    ("email reschedule", "writes"),
    ("email domains", "reads"),
    ("email domains list", "reads"),
    ("email domains add", "writes"),
    ("email domains show", "reads"),
    ("email domains verify", "writes"),
    ("email domains dns", "writes"),
    ("email domains set", "writes"),
    ("email domains remove", "destroys"),
    ("email keys", "reads"),
    ("email keys list", "reads"),
    ("email keys create", "writes"),
    ("email keys remove", "destroys"),
    ("email connect", "writes"),
    ("email audiences", "reads"),
    ("email audiences list", "reads"),
    ("email audiences create", "writes"),
    ("email audiences rename", "writes"),
    ("email audiences remove", "destroys"),
    ("email contacts", "reads"),
    ("email contacts list", "reads"),
    ("email contacts add", "writes"),
    ("email contacts update", "writes"),
    ("email contacts import", "writes"),
    ("email contacts remove", "destroys"),
    ("email broadcasts", "reads"),
    ("email broadcasts list", "reads"),
    ("email broadcasts show", "reads"),
    ("email broadcasts create", "writes"),
    ("email broadcasts update", "writes"),
    ("email broadcasts cancel", "writes"),
    ("email broadcasts stop", "writes"),
    ("email broadcasts send", "starts"),
    ("email broadcasts test", "starts"),
    ("email broadcasts remove", "destroys"),
    ("email templates", "reads"),
    ("email templates list", "reads"),
    ("email templates show", "reads"),
    ("email templates preview", "reads"),
    ("email templates create", "writes"),
    ("email templates update", "writes"),
    ("email templates publish", "writes"),
    ("email templates duplicate", "writes"),
    ("email templates remove", "destroys"),
    ("email webhooks", "reads"),
    ("email webhooks list", "reads"),
    ("email webhooks deliveries", "reads"),
    ("email webhooks add", "writes"),
    ("email webhooks update", "writes"),
    ("email webhooks test", "starts"),
    ("email webhooks retry", "starts"),
    ("email webhooks remove", "destroys"),
    ("email received", "reads"),
    ("email received list", "reads"),
    ("email received show", "reads"),
    ("email received raw", "reads"),
    ("email received attachment", "reads"),
    ("email suppressions", "reads"),
    ("email suppressions list", "reads"),
    ("email suppressions add", "writes"),
    ("email suppressions remove", "destroys"),
    ("email requests", "reads"),
    ("email plan", "reads"),
    ("email withdraw", "destroys"),
    ("monitors rotate", "destroys"),
    ("alerts", "reads"),
    ("alerts list", "reads"),
    ("alerts add", "writes"),
    ("alerts edit", "writes"),
    ("alerts pause", "writes"),
    ("alerts resume", "writes"),
    ("alerts rm", "destroys"),
    ("rules", "reads"),
    ("redirects", "reads"),
    ("redirects list", "reads"),
    ("redirects add", "writes"),
    ("redirects rm", "writes"),
    ("headers", "reads"),
    ("headers list", "reads"),
    ("headers set", "writes"),
    ("headers rm", "writes"),
    ("headers security", "writes"),
    ("cors", "writes"),
    ("routes", "reads"),
    ("routes list", "reads"),
    ("routes add", "writes"),
    ("routes rm", "writes"),
    ("error-page", "writes"),
    ("freeze", "reads"),
    ("freeze status", "reads"),
    ("freeze now", "writes"),
    ("freeze window", "writes"),
    ("freeze lift", "writes"),
    ("schedule", "reads"),
    ("schedule list", "reads"),
    ("schedule add", "writes"),
    ("schedule rm", "writes"),
    ("env auto-promote", "reads"),
    ("env auto-promote list", "reads"),
    ("env auto-promote add", "writes"),
    ("env auto-promote rm", "writes"),
    ("env protect", "writes"),
    ("env unprotect", "writes"),
];

pub fn run(root: &Command, words: &[String], brief: bool, format: Format) -> anyhow::Result<()> {
    if words.is_empty() && !brief {
        let schema = describe(root);
        if !format.answered_in_json(&schema) {
            draw(&schema);
        }
        return Ok(());
    }

    let (command, path) = find(root, words)?;
    let globals = names_of_globals(root);
    if brief {
        let index = Index {
            tool: "fundaia",
            version: env!("CARGO_PKG_VERSION"),
            more: "`fundaia schema <comando>` trae los argumentos de uno. Un asterisco marca lo que borra o sobrescribe.",
            commands: lines_under(command, &path, &globals),
        };
        if !format.answered_in_json(&index) {
            print_lines(&index.commands);
        }
        return Ok(());
    }

    let part = Part {
        tool: "fundaia",
        version: env!("CARGO_PKG_VERSION"),
        globals: globals.iter().map(|name| format!("--{name}")).collect(),
        commands: entries_of(command, &path, &globals),
    };
    if !format.answered_in_json(&part) {
        print_part(&part);
    }
    Ok(())
}

fn find<'a>(root: &'a Command, words: &[String]) -> anyhow::Result<(&'a Command, String)> {
    let mut current = root;
    let mut path = Vec::new();
    for word in words.iter().flat_map(|word| word.split_whitespace()) {
        current = current.find_subcommand(word).ok_or_else(|| {
            Refused::not_found(format!(
                "`fundaia {}` no es un comando. `fundaia schema --brief` los lista",
                [&path.join(" "), word].join(" ").trim()
            ))
        })?;
        path.push(current.get_name());
    }
    Ok((current, path.join(" ")))
}

fn names_of_globals(root: &Command) -> Vec<String> {
    root.get_arguments()
        .filter(|argument| worth_publishing(argument))
        .filter_map(|argument| argument.get_long().map(ToOwned::to_owned))
        .collect()
}

fn entries_of(command: &Command, path: &str, globals: &[String]) -> Vec<CommandEntry> {
    let mut entries = Vec::new();
    if !path.is_empty() {
        entries.push(entry_of(command, path));
    }
    collect(command, path, &mut entries);
    for entry in &mut entries {
        entry.arguments.retain(|argument| {
            !argument
                .long
                .as_ref()
                .is_some_and(|long| globals.contains(long))
        });
    }
    entries
}

fn lines_under(command: &Command, path: &str, globals: &[String]) -> Vec<Line> {
    let children: Vec<&Command> = command
        .get_subcommands()
        .filter(|child| child.get_name() != "help")
        .collect();
    if children.is_empty() {
        return vec![line_of(&entry_of(command, path), globals)];
    }
    children
        .into_iter()
        .map(|child| line_of(&entry_of(child, &below(path, child)), globals))
        .collect()
}

fn line_of(entry: &CommandEntry, globals: &[String]) -> Line {
    Line {
        usage: shape_of(entry, globals),
        about: first_sentence(&entry.about),
        effect: strongest_under(entry),
    }
}

fn strongest_under(entry: &CommandEntry) -> &'static str {
    ["destroys", "starts", "writes"]
        .into_iter()
        .find(|effect| {
            entry.effect == *effect
                || entry
                    .subcommands
                    .iter()
                    .any(|child| !child.ends_with(" help") && effect_of(child) == *effect)
        })
        .unwrap_or(entry.effect)
}

fn shape_of(entry: &CommandEntry, globals: &[String]) -> String {
    let children: Vec<String> = entry
        .subcommands
        .iter()
        .filter(|child| !child.ends_with(" help"))
        .map(|child| {
            let name = child.rsplit(' ').next().unwrap_or_default();
            let mark = if effect_of(child) == "destroys" {
                "*"
            } else {
                ""
            };
            format!("{name}{mark}")
        })
        .collect();
    let mut words = vec![entry.path.clone()];
    if !children.is_empty() {
        let whole = entry
            .arguments
            .iter()
            .filter(|argument| argument.kind == "positional")
            .map(|argument| format!("[{}]", argument.name));
        words.extend(whole);
        words.push(children.join("|"));
        return words.join(" ");
    }
    words.extend(
        entry
            .arguments
            .iter()
            .filter(|argument| {
                !argument
                    .long
                    .as_ref()
                    .is_some_and(|long| globals.contains(long))
            })
            .map(|argument| match (argument.kind, argument.long.as_deref()) {
                ("positional", _) if argument.required => format!("<{}>", argument.name),
                (_, Some(long)) if argument.required => format!("--{long}"),
                (_, Some(long)) => format!("[--{long}]"),
                _ => format!("[{}]", argument.name),
            }),
    );
    words.join(" ")
}

fn first_sentence(about: &str) -> String {
    about
        .split(". ")
        .next()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_owned()
}

fn print_lines(lines: &[Line]) {
    for line in lines {
        println!(
            "  {} {}",
            line.usage.style(theme::strong()),
            line.effect.style(effect_style(line.effect))
        );
        println!("      {}", line.about.style(theme::muted()));
    }
}

fn print_part(part: &Part) {
    for entry in &part.commands {
        println!();
        println!(
            "  {} {}",
            shape_of(entry, &[]).style(theme::strong()),
            entry.effect.style(effect_style(entry.effect))
        );
        println!("  {}", entry.about.style(theme::muted()));
        for argument in &entry.arguments {
            let name = argument.long.as_ref().map_or_else(
                || format!("<{}>", argument.name),
                |long| format!("--{long}"),
            );
            println!("    {name:<20} {}", argument.help.as_deref().unwrap_or(""));
        }
    }
    println!();
}

fn below(path: &str, child: &Command) -> String {
    [path, child.get_name()].join(" ").trim().to_owned()
}

fn describe(root: &Command) -> Schema {
    let mut commands = Vec::new();
    collect(root, "", &mut commands);

    Schema {
        tool: "fundaia",
        version: env!("CARGO_PKG_VERSION"),
        about: root
            .get_about()
            .map(ToString::to_string)
            .unwrap_or_default(),
        json: JsonContract {
            flag: "--json",
            environment: "FUNDAIA_JSON=1",
            answers:
                "One compact JSON value on stdout, on one line. On a stream (logs, watch) one object per line, as they arrive. A write confirms by its exit code and prints nothing. An answer cut by its limit says so in one object on stderr: { notice: { message, shown, more } }.",
            failures:
                "One object on stderr: { error: { code, message, exit, retryable, causes?, hint?, suggestion? } }. `code` is the platform's own, `exit` is the number the process leaves.",
        },
        effects: EFFECTS
            .iter()
            .map(|(name, means)| Effect { name, means })
            .collect(),
        exits: Exit::all()
            .into_iter()
            .map(|exit| ExitClass {
                code: exit.code(),
                name: exit.name(),
                means: exit.meaning(),
                retryable: exit.retryable(),
                hint: crate::exit::hint(exit),
            })
            .chain([ExitClass {
                code: usage::EXIT,
                name: "usage",
                means: usage::MEANING,
                retryable: false,
                hint: Some(usage::HINT),
            }])
            .collect(),
        globals: root
            .get_arguments()
            .filter(|argument| worth_publishing(argument))
            .map(describe_argument)
            .collect(),
        commands,
    }
}

fn collect(parent: &Command, prefix: &str, into: &mut Vec<CommandEntry>) {
    for command in parent.get_subcommands() {
        if command.get_name() == "help" {
            continue;
        }

        let path = below(prefix, command);
        into.push(entry_of(command, &path));
        collect(command, &path, into);
    }
}

fn entry_of(command: &Command, path: &str) -> CommandEntry {
    CommandEntry {
        path: path.to_owned(),
        aliases: command
            .get_visible_aliases()
            .map(ToOwned::to_owned)
            .collect(),
        about: command
            .get_about()
            .map(ToString::to_string)
            .unwrap_or_default(),
        detail: command.get_long_about().map(ToString::to_string),
        effect: effect_of(path),
        arguments: command
            .get_arguments()
            .filter(|argument| worth_publishing(argument) && argument.get_id() != ONLY_IN_GLOBALS)
            .map(describe_argument)
            .collect(),
        subcommands: command
            .get_subcommands()
            .map(|child| format!("{path} {}", child.get_name()))
            .collect(),
    }
}

fn worth_publishing(argument: &Arg) -> bool {
    !matches!(argument.get_id().as_str(), "help" | "version")
}

fn describe_argument(argument: &Arg) -> Argument {
    let takes_value = !matches!(
        argument.get_action(),
        ArgAction::SetTrue | ArgAction::SetFalse | ArgAction::Count
    );

    Argument {
        name: argument.get_id().to_string(),
        kind: if argument.is_positional() {
            "positional"
        } else if takes_value {
            "option"
        } else {
            "flag"
        },
        required: argument.is_required_set(),
        many: matches!(argument.get_action(), ArgAction::Append)
            || argument.get_value_delimiter().is_some(),
        long: argument.get_long().map(ToOwned::to_owned),
        short: argument.get_short().map(|short| short.to_string()),
        value: takes_value
            .then(|| argument.get_value_names().and_then(|names| names.first()))
            .flatten()
            .map(ToString::to_string),
        default: takes_value
            .then(|| argument.get_default_values().first())
            .flatten()
            .map(|value| value.to_string_lossy().into_owned()),
        environment: argument
            .get_env()
            .map(|name| name.to_string_lossy().into_owned()),
        help: argument.get_help().map(ToString::to_string),
    }
}

pub fn reference(root: &Command) -> String {
    lines_under(root, "", &names_of_globals(root))
        .iter()
        .map(|line| {
            format!(
                "- `fundaia {}`: {} *({})*",
                line.usage, line.about, line.effect
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn effect_of(path: &str) -> &'static str {
    EFFECT_OF
        .iter()
        .find(|(command, _)| *command == path)
        .map_or("destroys", |(_, effect)| effect)
}

fn draw(schema: &Schema) {
    println!();
    println!(
        "  {} {}",
        "fundaia".style(theme::strong()),
        schema.version.style(theme::muted()),
    );
    println!(
        "  {}",
        "`fundaia schema --json` trae esto mismo con cada argumento.".style(theme::muted())
    );
    println!();

    let mut commands = Table::new(&["COMANDO", "EFECTO", "QUÉ HACE"]);
    for command in &schema.commands {
        commands.push(vec![
            Cell::styled(command.path.as_str(), theme::strong()),
            Cell::styled(command.effect, effect_style(command.effect)),
            Cell::plain(command.about.as_str()),
        ]);
    }
    commands.print();

    println!();
    let mut exits = Table::new(&["SALIDA", "CLASE", "REPETIR", "QUÉ HACER"]);
    for exit in &schema.exits {
        exits.push(vec![
            Cell::plain(exit.code.to_string()),
            Cell::styled(exit.name, theme::strong()),
            Cell::plain(if exit.retryable { "sí" } else { "no" }),
            Cell::plain(exit.hint.unwrap_or("")),
        ]);
    }
    exits.print();
    println!();
}

fn effect_style(effect: &str) -> owo_colors::Style {
    match effect {
        "destroys" => theme::danger(),
        "starts" => theme::warning(),
        "reads" | "local" => theme::muted(),
        _ => theme::strong(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_say_what_every_command_does() {
        let unannotated: Vec<String> = paths()
            .into_iter()
            .filter(|path| !EFFECT_OF.iter().any(|(command, _)| command == path))
            .collect();

        assert_eq!(unannotated, Vec::<String>::new());
    }

    #[test]
    fn it_should_annotate_nothing_that_cannot_be_typed() {
        let known = paths();
        let stale: Vec<&str> = EFFECT_OF
            .iter()
            .map(|(command, _)| *command)
            .filter(|command| !known.iter().any(|path| path == command))
            .collect();

        assert_eq!(stale, Vec::<&str>::new());
    }

    #[test]
    fn it_should_annotate_every_command_with_one_of_the_five_effects() {
        let invented: Vec<&str> = EFFECT_OF
            .iter()
            .map(|(_, effect)| *effect)
            .filter(|effect| !EFFECTS.iter().any(|(name, _)| name == effect))
            .collect();

        assert_eq!(invented, Vec::<&str>::new());
    }

    #[test]
    fn it_should_name_every_command_once() {
        let paths = paths();
        assert_eq!(
            paths.iter().collect::<std::collections::HashSet<_>>().len(),
            paths.len()
        );
    }

    #[test]
    fn it_should_mark_deleting_a_service_as_destructive() {
        assert_eq!(effect_of("delete"), "destroys");
    }

    #[test]
    fn it_should_mark_listing_invoices_as_a_read() {
        assert_eq!(effect_of("billing invoices"), "reads");
    }

    #[test]
    fn it_should_mark_changing_the_billing_details_as_a_write() {
        assert_eq!(effect_of("billing details set"), "writes");
    }

    #[test]
    fn it_should_mark_the_billing_details_link_as_a_write_because_it_can_send_it() {
        assert_eq!(effect_of("billing details link"), "writes");
    }

    #[test]
    fn it_should_publish_the_consent_that_replacing_invoices_takes() {
        let schema = describe(&crate::cli::built());
        let set = schema
            .commands
            .iter()
            .find(|command| command.path == "billing details set")
            .expect("`billing details set` is a command");

        assert!(set
            .arguments
            .iter()
            .any(|argument| argument.long.as_deref() == Some("yes")));
    }

    #[test]
    fn it_should_publish_the_flag_that_republishes_the_ledger() {
        let schema = describe(&crate::cli::built());
        let ledger = schema
            .commands
            .iter()
            .find(|command| command.path == "billing ledger")
            .expect("`billing ledger` is a command");

        assert!(ledger
            .arguments
            .iter()
            .any(|argument| argument.long.as_deref() == Some("publish")));
    }

    #[test]
    fn it_should_mark_deploying_as_something_that_starts() {
        assert_eq!(effect_of("deploy"), "starts");
    }

    #[test]
    fn it_should_treat_a_command_it_has_never_heard_of_as_the_worst_case() {
        assert_eq!(effect_of("something-added-later"), "destroys");
    }

    #[test]
    fn it_should_publish_the_confirmation_that_deleting_a_service_needs() {
        let schema = describe(&crate::cli::built());
        let delete = schema
            .commands
            .iter()
            .find(|command| command.path == "delete")
            .expect("`delete` is a command");

        assert!(delete
            .arguments
            .iter()
            .any(|argument| argument.name == "confirm"));
    }

    #[test]
    fn it_should_mark_rolling_back_a_restore_as_destructive() {
        assert_eq!(effect_of("backups rollback"), "destroys");
    }

    #[test]
    fn it_should_publish_the_confirmation_that_rolling_back_a_restore_needs() {
        let schema = describe(&crate::cli::built());
        let rollback = schema
            .commands
            .iter()
            .find(|command| command.path == "backups rollback")
            .expect("`backups rollback` is a command");

        assert!(rollback
            .arguments
            .iter()
            .any(|argument| argument.name == "confirm"));
    }

    #[test]
    fn it_should_publish_the_new_environment_a_restore_can_go_to() {
        let schema = describe(&crate::cli::built());
        let restore = schema
            .commands
            .iter()
            .find(|command| command.path == "backups restore")
            .expect("`backups restore` is a command");

        assert!(restore
            .arguments
            .iter()
            .any(|argument| argument.long.as_deref() == Some("new-environment")));
    }

    #[test]
    fn it_should_publish_the_environment_variable_that_carries_the_token() {
        let schema = describe(&crate::cli::built());
        let token = schema
            .globals
            .iter()
            .find(|argument| argument.name == "token")
            .expect("`--token` is global");

        assert_eq!(token.environment.as_deref(), Some("FUNDAIA_TOKEN"));
    }

    #[test]
    fn it_should_publish_a_list_argument_as_one_that_takes_many() {
        let schema = describe(&crate::cli::built());
        let new = schema
            .commands
            .iter()
            .find(|command| command.path == "new")
            .expect("`new` is a command");

        let connect = new
            .arguments
            .iter()
            .find(|argument| argument.name == "connect_to")
            .expect("`--connect-to` is an argument of `new`");

        assert!(connect.many);
    }

    #[test]
    fn it_should_publish_no_value_for_a_flag_that_takes_none() {
        let schema = describe(&crate::cli::built());
        let upload = schema
            .commands
            .iter()
            .find(|command| command.path == "new")
            .and_then(|command| {
                command
                    .arguments
                    .iter()
                    .find(|argument| argument.name == "upload")
            })
            .expect("`--upload` is a flag of `new`");

        assert_eq!(upload.value, None);
    }

    #[test]
    fn it_should_publish_no_default_for_a_flag_that_takes_none() {
        let schema = describe(&crate::cli::built());
        let upload = schema
            .commands
            .iter()
            .find(|command| command.path == "new")
            .and_then(|command| {
                command
                    .arguments
                    .iter()
                    .find(|argument| argument.name == "upload")
            })
            .expect("`--upload` is a flag of `new`");

        assert_eq!(upload.default, None);
    }

    #[test]
    fn it_should_publish_the_default_of_an_option_that_has_one() {
        let schema = describe(&crate::cli::built());
        let branch = schema
            .commands
            .iter()
            .find(|command| command.path == "new")
            .and_then(|command| {
                command
                    .arguments
                    .iter()
                    .find(|argument| argument.name == "branch")
            })
            .expect("`--branch` is an option of `new`");

        assert_eq!(branch.default.as_deref(), Some("main"));
    }

    #[test]
    fn it_should_publish_clap_s_own_flags_nowhere() {
        let schema = describe(&crate::cli::built());
        let clap_s_own: Vec<&Argument> = schema
            .commands
            .iter()
            .flat_map(|command| command.arguments.iter())
            .filter(|argument| argument.name == "help" || argument.name == "version")
            .collect();

        assert_eq!(clap_s_own.len(), 0);
    }

    #[test]
    fn it_should_explain_every_effect_it_annotates_with() {
        let unexplained: Vec<&str> = EFFECTS
            .iter()
            .filter(|(_, means)| means.is_empty())
            .map(|(name, _)| *name)
            .collect();

        assert_eq!(unexplained, Vec::<&str>::new());
    }

    #[test]
    fn it_should_publish_every_exit_class_the_binary_can_leave() {
        assert_eq!(
            describe(&crate::cli::built()).exits.len(),
            Exit::all().len() + 1
        );
    }

    #[test]
    fn it_should_publish_an_exit_class_with_its_advice_as_well_as_its_meaning() {
        let schema = describe(&crate::cli::built());
        let unauthorized = schema
            .exits
            .iter()
            .find(|class| class.name == "unauthorized")
            .expect("`unauthorized` is a class");

        assert!(unauthorized
            .hint
            .is_some_and(|advice| advice.contains("fundaia login")));
    }

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    fn part_of(line: &str) -> Vec<CommandEntry> {
        let root = crate::cli::built();
        let (command, path) = find(&root, &words(line)).expect("that is a command");
        entries_of(command, &path, &names_of_globals(&root))
    }

    #[test]
    fn it_should_describe_one_command_without_the_global_options() {
        let named: Vec<String> = part_of("diagnose")
            .into_iter()
            .flat_map(|entry| entry.arguments)
            .map(|argument| argument.name)
            .collect();
        assert_eq!(named, ["project", "service", "evidence"]);
    }

    #[test]
    fn it_should_describe_a_group_with_what_is_under_it() {
        let paths: Vec<String> = part_of("hooks")
            .into_iter()
            .map(|entry| entry.path)
            .collect();
        assert_eq!(paths, ["hooks", "hooks list", "hooks add", "hooks rm"]);
    }

    #[test]
    fn it_should_refuse_to_describe_what_is_not_a_command() {
        let refused = find(&crate::cli::built(), &words("logz")).unwrap_err();
        assert_eq!(crate::exit::classify(&refused).code(), 3);
    }

    #[test]
    fn it_should_mark_in_a_group_what_destroys() {
        let root = crate::cli::built();
        let index = lines_under(&root, "", &names_of_globals(&root));
        assert!(index.iter().any(|line| line.usage == "hooks list|add|rm*"));
    }

    #[test]
    fn it_should_keep_the_index_of_commands_small() {
        let root = crate::cli::built();
        let index = lines_under(&root, "", &names_of_globals(&root));
        let bytes = serde_json::to_vec(&index).map_or(usize::MAX, |bytes| bytes.len());
        assert!(bytes < 24 * 1024, "the index weighs {bytes} bytes");
    }

    #[test]
    fn it_should_publish_the_class_of_a_usage_error() {
        assert!(describe(&crate::cli::built())
            .exits
            .iter()
            .any(|exit| exit.code == 2));
    }

    fn paths() -> Vec<String> {
        let mut found = Vec::new();
        collect(&crate::cli::built(), "", &mut found);
        found.into_iter().map(|entry| entry.path).collect()
    }
}
