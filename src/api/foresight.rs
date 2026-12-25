use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::task::JoinHandle;

use super::client::ApiClient;

const PROJECT: &str = "{project}";
const SERVICE: &str = "{service}";
const PROJECTS_PATH: &str = "/api/infra/projects";
const MOST_REQUESTS: usize = 8;
const ROUTES_KEPT: usize = 200;
const ACCOUNTS_KEPT: usize = 4;
const SHORTEST_IDENTIFIER: usize = 12;

type Names = BTreeMap<String, String>;

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Memory {
    #[serde(default)]
    accounts: Vec<Account>,
}

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
struct Account {
    key: String,
    #[serde(default)]
    projects: Names,
    #[serde(default)]
    services: BTreeMap<String, Names>,
    #[serde(default)]
    routes: Vec<Route>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Route {
    key: String,
    paths: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
struct Subject {
    project: Option<String>,
    service: Option<String>,
    shape: Vec<String>,
}

#[derive(Default)]
struct State {
    file: Option<PathBuf>,
    account: Account,
    environment: String,
    running: HashMap<String, JoinHandle<Result<Value>>>,
    asked: Vec<String>,
}

pub struct Foresight {
    words: Vec<String>,
    replays: bool,
    state: Mutex<State>,
}

impl Foresight {
    pub fn of(words: Vec<String>, replays: bool) -> Self {
        Self {
            words,
            replays,
            state: Mutex::new(State::default()),
        }
    }

    pub fn blind() -> Self {
        Self::of(Vec::new(), false)
    }

    pub fn begin(&self, client: &ApiClient, file: Option<PathBuf>, account_key: &str) {
        let Some(file) = file else { return };
        let account = read(&file)
            .accounts
            .into_iter()
            .find(|account| account.key == account_key)
            .unwrap_or_else(|| Account {
                key: account_key.to_owned(),
                ..Account::default()
            });
        let environment = client.environment().unwrap_or_default().to_owned();
        let expected = account.expected(&self.words, &environment, self.replays);

        let mut state = self.state();
        state.running = expected
            .into_iter()
            .map(|path| {
                let client = client.clone();
                let asked = path.clone();
                (
                    path,
                    tokio::spawn(async move { client.fetch(&asked).await }),
                )
            })
            .collect();
        state.file = Some(file);
        state.account = account;
        state.environment = environment;
    }

    pub async fn take(&self, path: &str) -> Option<Result<Value>> {
        let running = {
            let mut state = self.state();
            if !state.asked.iter().any(|asked| asked == path) {
                state.asked.push(path.to_owned());
            }
            state.running.remove(path)
        };
        running?.await.ok()
    }

    pub fn forget(&self) {
        for (_, running) in self.state().running.drain() {
            running.abort();
        }
    }

    pub fn learn_projects<'a>(&self, projects: impl Iterator<Item = [&'a str; 3]>) {
        self.state().account.projects = names_of(projects);
    }

    pub fn learn_services<'a>(
        &self,
        project_id: &str,
        services: impl Iterator<Item = [&'a str; 3]>,
    ) {
        let mut state = self.state();
        let place = place_of(project_id, &state.environment);
        state.account.services.insert(place, names_of(services));
    }

    pub fn remember(&self) {
        let mut state = self.state();
        let Some(file) = state.file.clone() else {
            return;
        };
        if self.replays {
            let (asked, environment) = (state.asked.clone(), state.environment.clone());
            state.account.learn(&self.words, &environment, &asked);
        }

        let before = read(&file);
        let after = before.clone().with(state.account.clone());
        if after != before {
            write(&file, &after);
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Memory {
    fn with(mut self, account: Account) -> Self {
        self.accounts.retain(|known| known.key != account.key);
        self.accounts.push(account);
        let extra = self.accounts.len().saturating_sub(ACCOUNTS_KEPT);
        self.accounts.drain(..extra);
        self
    }
}

impl Account {
    fn subject_of(&self, words: &[String], environment: &str) -> Subject {
        let mut subject = Subject {
            project: None,
            service: None,
            shape: Vec::with_capacity(words.len()),
        };
        for word in words {
            let needle = word.to_lowercase();
            let services = subject
                .project
                .as_ref()
                .and_then(|project| self.services.get(&place_of(project, environment)));

            if subject.project.is_none() {
                if let Some(id) = self.projects.get(&needle) {
                    subject.project = Some(id.clone());
                    subject.shape.push(PROJECT.to_owned());
                    continue;
                }
            } else if subject.service.is_none() {
                if let Some(id) = services.and_then(|names| names.get(&needle)) {
                    subject.service = Some(id.clone());
                    subject.shape.push(SERVICE.to_owned());
                    continue;
                }
            }
            subject.shape.push(word.clone());
        }
        subject
    }

    fn expected(&self, words: &[String], environment: &str, replays: bool) -> Vec<String> {
        let subject = self.subject_of(words, environment);
        let known = replays
            .then(|| {
                [exactly(words, environment), alike(&subject, environment)]
                    .iter()
                    .find_map(|key| self.routes.iter().find(|route| route.key == *key))
            })
            .flatten();

        if let Some(route) = known {
            return route
                .paths
                .iter()
                .filter_map(|path| subject.place_in(path))
                .collect();
        }

        match (&subject.project, &subject.service) {
            (Some(project), Some(_)) => {
                vec![
                    PROJECTS_PATH.to_owned(),
                    services_path(project, environment),
                ]
            }
            _ => Vec::new(),
        }
    }

    fn learn(&mut self, words: &[String], environment: &str, asked: &[String]) {
        let asked: Vec<&String> = asked.iter().filter(|path| !carries_a_text(path)).collect();
        if !(2..=MOST_REQUESTS).contains(&asked.len()) {
            return;
        }
        let subject = self.subject_of(words, environment);
        let paths: Vec<String> = asked
            .iter()
            .map(|path| subject.taken_out_of(path))
            .collect();
        let (pinned, general): (Vec<String>, Vec<String>) =
            paths.iter().cloned().partition(|path| names_a_row(path));

        if !pinned.is_empty() {
            self.keep(exactly(words, environment), paths);
        }
        if general.len() > 1 {
            self.keep(alike(&subject, environment), general);
        }
    }

    fn keep(&mut self, key: String, paths: Vec<String>) {
        if self
            .routes
            .iter()
            .any(|route| route.key == key && route.paths == paths)
        {
            return;
        }
        self.routes.retain(|route| route.key != key);
        self.routes.push(Route { key, paths });
        let extra = self.routes.len().saturating_sub(ROUTES_KEPT);
        self.routes.drain(..extra);
    }
}

impl Subject {
    fn place_in(&self, path: &str) -> Option<String> {
        let mut placed = path.to_owned();
        for (mark, id) in [(PROJECT, &self.project), (SERVICE, &self.service)] {
            if placed.contains(mark) {
                placed = placed.replace(mark, id.as_deref()?);
            }
        }
        Some(placed)
    }

    fn taken_out_of(&self, path: &str) -> String {
        let mut general = path.to_owned();
        for (mark, id) in [(PROJECT, &self.project), (SERVICE, &self.service)] {
            if let Some(id) = id {
                general = general.replace(id.as_str(), mark);
            }
        }
        general
    }
}

pub fn erase(file: &Path) {
    drop(std::fs::remove_file(file));
}

pub fn account_key(base: &str, token: &str) -> String {
    fingerprint(&[base, token])
}

pub fn services_path(project_id: &str, environment: &str) -> String {
    let query = if environment.is_empty() {
        String::new()
    } else {
        format!("?environment={}", super::client::escaped(environment))
    };
    format!("{PROJECTS_PATH}/{project_id}/services{query}")
}

fn exactly(words: &[String], environment: &str) -> String {
    let mut parts = vec!["exactly", environment];
    parts.extend(words.iter().map(String::as_str));
    fingerprint(&parts)
}

fn alike(subject: &Subject, environment: &str) -> String {
    let mut parts = vec!["alike", environment];
    parts.extend(subject.shape.iter().map(String::as_str));
    fingerprint(&parts)
}

fn fingerprint(parts: &[&str]) -> String {
    Sha256::digest(parts.join("\u{1f}"))
        .iter()
        .take(12)
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn names_a_row(path: &str) -> bool {
    path.split(['/', '?', '&', '=']).any(|part| {
        part.split_once('_').is_some_and(|(kind, rest)| {
            kind.len() <= 4
                && kind.bytes().all(|byte| byte.is_ascii_lowercase())
                && rest.len() >= SHORTEST_IDENTIFIER
                && rest.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
    })
}

fn carries_a_text(path: &str) -> bool {
    path.contains("%40")
        || path.split_once('?').is_some_and(|(_, query)| {
            query
                .split('&')
                .any(|pair| pair.starts_with("q=") || pair.starts_with("search="))
        })
}

fn place_of(project_id: &str, environment: &str) -> String {
    format!("{project_id} {environment}")
}

fn names_of<'a>(rows: impl Iterator<Item = [&'a str; 3]>) -> Names {
    rows.flat_map(|[id, slug, name]| {
        [id.to_owned(), slug.to_lowercase(), name.to_lowercase()].map(|word| (word, id.to_owned()))
    })
    .collect()
}

fn read(file: &Path) -> Memory {
    std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write(file: &Path, memory: &Memory) {
    let Ok(bytes) = serde_json::to_vec(memory) else {
        return;
    };
    let staged = file.with_extension(format!("{}.tmp", std::process::id()));
    if stage(&staged, &bytes).is_err() || std::fs::rename(&staged, file).is_err() {
        drop(std::fs::remove_file(&staged));
    }
}

#[cfg(unix)]
fn stage(staged: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(staged)?
        .write_all(bytes)
}

#[cfg(not(unix))]
fn stage(staged: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::write(staged, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIENDA: &str = "prj_0mxdfy3bc24cd37dbcd1d516e";
    const API: &str = "sve_0mxdg8e6y78acbe0d8d963cf2";
    const WEB: &str = "sve_0mxdg8ejxb2c19ac8cb1e47f2";
    const NEWEST: &str = "dep_0mxzzm43g87330f53ab167e42";

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    fn account() -> Account {
        Account {
            key: "one".to_owned(),
            projects: names_of([[TIENDA, "tienda", "Tienda"]].into_iter()),
            services: BTreeMap::from([(
                place_of(TIENDA, ""),
                names_of([[API, "api", "API"], [WEB, "web", "Web"]].into_iter()),
            )]),
            routes: Vec::new(),
        }
    }

    fn asked_for(service: &str) -> Vec<String> {
        vec![
            PROJECTS_PATH.to_owned(),
            services_path(TIENDA, ""),
            format!("/api/infra/services/{service}/deployments?limit=1"),
        ]
    }

    #[test]
    fn it_should_foresee_for_one_service_what_it_learned_with_another() {
        let mut account = account();
        account.learn(&words("logs tienda api"), "", &asked_for(API));
        assert_eq!(
            account.expected(&words("logs tienda web"), "", true),
            asked_for(WEB)
        );
    }

    #[test]
    fn it_should_foresee_only_the_names_for_a_command_it_has_never_seen() {
        assert_eq!(
            account().expected(&words("metrics tienda api"), "", true),
            vec![PROJECTS_PATH.to_owned(), services_path(TIENDA, "")]
        );
    }

    #[test]
    fn it_should_foresee_only_the_names_for_a_command_that_writes() {
        let mut account = account();
        account.learn(&words("deploy tienda api"), "", &asked_for(API));
        assert_eq!(
            account.expected(&words("deploy tienda api"), "", false),
            vec![PROJECTS_PATH.to_owned(), services_path(TIENDA, "")]
        );
    }

    #[test]
    fn it_should_foresee_nothing_for_a_project_it_does_not_know() {
        assert_eq!(
            account().expected(&words("logs otra api"), "", true),
            Vec::<String>::new()
        );
    }

    #[test]
    fn it_should_keep_the_row_of_one_service_away_from_another() {
        let mut account = account();
        let mut asked = asked_for(API);
        asked.push(format!("/api/infra/deployments/{NEWEST}/log?after=0"));
        account.learn(&words("logs tienda api"), "", &asked);
        assert_eq!(
            account.expected(&words("logs tienda web"), "", true),
            asked_for(WEB)
        );
    }

    #[test]
    fn it_should_foresee_the_row_the_very_same_command_read_last() {
        let mut account = account();
        let mut asked = asked_for(API);
        asked.push(format!("/api/infra/deployments/{NEWEST}/log?after=0"));
        account.learn(&words("logs tienda api"), "", &asked);
        assert_eq!(account.expected(&words("logs tienda api"), "", true), asked);
    }

    #[test]
    fn it_should_tell_two_environments_apart() {
        let mut account = account();
        account.learn(&words("logs tienda api"), "", &asked_for(API));
        assert_eq!(
            account.expected(&words("logs tienda api"), "staging", true),
            Vec::<String>::new()
        );
    }

    #[test]
    fn it_should_not_learn_a_command_that_asks_without_end() {
        let mut account = account();
        let asked: Vec<String> = (0..=MOST_REQUESTS).map(|n| format!("/{n}")).collect();
        account.learn(&words("workflows wait"), "", &asked);
        assert_eq!(account.routes, Vec::<Route>::new());
    }

    #[test]
    fn it_should_write_down_no_word_of_the_command() {
        let mut account = account();
        let mut asked = asked_for(API);
        asked.push(format!(
            "/api/infra/projects/{TIENDA}/logs/search?hours=48&q=secreto"
        ));
        asked.push(format!(
            "/api/infra/projects/{TIENDA}/email/suppressions?search=secreto"
        ));
        account.learn(&words("grep tienda secreto"), "", &asked);
        assert!(!serde_json::to_string(&account.routes)
            .unwrap()
            .contains("secreto"));
    }

    #[test]
    fn it_should_forget_the_oldest_command_past_its_limit() {
        let mut account = account();
        for turn in 0..=ROUTES_KEPT {
            account.keep(turn.to_string(), Vec::new());
        }
        assert_eq!(account.routes[0].key, "1");
    }

    #[test]
    fn it_should_read_back_what_it_wrote() {
        let file = std::env::temp_dir().join(format!("foresight-{}.json", std::process::id()));
        let memory = Memory::default().with(account());
        write(&file, &memory);
        let found = read(&file);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(found, memory);
    }

    #[test]
    fn it_should_start_afresh_from_a_file_it_cannot_read() {
        assert_eq!(read(Path::new("/nonexistent/f.json")), Memory::default());
    }
}
