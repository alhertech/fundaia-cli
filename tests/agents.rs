mod support;

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use support::{answered, json_of, route, stdout_of, FakeInstance, Route};

const PROJECTS: &str =
    r#"{ "projects": [{ "id": "prj_tienda000001", "slug": "tienda", "name": "Tienda" }] }"#;
const SERVICES: &str = r#"{ "services": [
    { "id": "sve_api000000001", "serviceId": "svc_api000000001", "name": "API", "slug": "api", "kind": "application", "state": "active" }
] }"#;
const DEPLOYMENTS: &str = r#"{ "deployments": [
    { "id": "dep_roto00000002", "number": 2, "status": "failed", "trigger": "manual", "failureMessage": "exit 1", "createdAt": "2026-12-25T10:00:00Z" },
    { "id": "dep_bueno0000001", "number": 1, "status": "active", "trigger": "manual", "createdAt": "2026-12-24T10:00:00Z" }
] }"#;
const DEPLOYMENT: &str = r#"{
    "deployment": { "id": "dep_roto00000002", "number": 2, "status": "failed", "trigger": "manual", "failureMessage": "exit 1", "createdAt": "2026-12-25T10:00:00Z" },
    "pipeline": { "finished": true, "succeeded": false, "stages": [
        { "id": "checkout", "label": "Código", "state": "done" },
        { "id": "build", "label": "Construcción", "state": "failed" }
    ] }
}"#;
const ACCEPTED: &str = r#"{ "deployment": { "id": "dep_roto00000002", "number": 2, "status": "queued", "trigger": "manual", "createdAt": "2026-12-25T10:00:00Z" } }"#;
const LOG: &str = r#"{ "lines": [
    { "sequence": 7, "stream": "build", "level": "error", "message": "missing script: build", "stage": "build" }
] }"#;
const DIAGNOSIS: &str = r#"{ "diagnosis": { "verdict": "broken", "summary": "El último despliegue falló.", "findings": [
    { "severity": "critical", "message": "Falló la construcción.", "next": { "tool": "read_logs", "arguments": { "project": "tienda", "service": "api", "number": 2 } } }
] } }"#;
const INCIDENTS: &str = r#"{ "incidents": [
    { "id": "inc_1", "shape": "timeout", "level": "error", "occurrences": 9, "firstSeenAt": "2026-12-24T10:00:00Z", "lastSeenAt": "2026-12-25T10:00:00Z", "status": "open" },
    { "id": "inc_2", "shape": "refused", "level": "error", "occurrences": 2, "firstSeenAt": "2026-12-24T10:00:00Z", "lastSeenAt": "2026-12-24T10:00:00Z", "status": "open" }
] }"#;
const USAGE: &str = r#"{ "samples": [
    { "at": "2026-12-25T10:00:00Z", "cpuMillicores": 20, "memoryBytes": 100, "memoryLimitBytes": 1000 }
] }"#;

fn shop() -> FakeInstance {
    FakeInstance::start(routes())
}

fn routes() -> Vec<Route> {
    vec![
        route("GET", "/api/infra/projects", PROJECTS),
        route(
            "GET",
            "/api/infra/projects/prj_tienda000001/services",
            SERVICES,
        ),
        route(
            "GET",
            "/api/infra/services/sve_api000000001/deployments",
            DEPLOYMENTS,
        ),
        route(
            "POST",
            "/api/infra/services/sve_api000000001/deploy",
            ACCEPTED,
        ),
        route("GET", "/api/infra/deployments/dep_roto00000002", DEPLOYMENT),
        route("GET", "/api/infra/deployments/dep_roto00000002/log", LOG),
        route(
            "GET",
            "/api/infra/services/sve_api000000001/diagnosis",
            DIAGNOSIS,
        ),
        route(
            "GET",
            "/api/infra/services/sve_api000000001/incidents",
            INCIDENTS,
        ),
        route("GET", "/api/infra/services/sve_api000000001/usage", USAGE),
    ]
}

fn failure_of(output: &Output) -> serde_json::Value {
    String::from_utf8_lossy(&output.stderr)
        .lines()
        .find_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .unwrap_or_default()
}

struct Desk {
    directory: PathBuf,
}

impl Desk {
    fn named(name: &str) -> Self {
        let directory =
            std::env::temp_dir().join(format!("fundaia-agents-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&directory).expect("the temporary directory takes a folder");
        Self { directory }
    }

    fn config(&self) -> PathBuf {
        self.directory.join("config.toml")
    }

    fn memory(&self) -> String {
        std::fs::read_to_string(self.directory.join("foresight.json")).unwrap_or_default()
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.directory));
    }
}

#[test]
fn it_should_answer_a_usage_error_in_json_with_the_command_corrected() {
    let output = shop().run(&["--json", "servics", "tienda"]);
    assert_eq!(
        failure_of(&output)["error"]["suggestion"],
        "fundaia --url http://OCULTO --token OCULTO --json services tienda"
            .replace("http://OCULTO", &url_in(&output))
    );
}

fn url_in(output: &Output) -> String {
    failure_of(output)["error"]["suggestion"]
        .as_str()
        .and_then(|line| line.split(' ').nth(2))
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn it_should_keep_leaving_two_when_the_arguments_do_not_parse() {
    assert_eq!(shop().run(&["--json", "logs"]).status.code(), Some(2));
}

#[test]
fn it_should_ask_for_one_deployment_when_it_only_needs_the_newest() {
    let instance = shop();
    instance.run(&["--json", "logs", "tienda", "api"]);
    assert_eq!(
        instance
            .request("GET", "/api/infra/services/sve_api000000001/deployments")
            .map(|request| request.query),
        Some("limit=1".to_owned())
    );
}

#[test]
fn it_should_print_only_the_fields_asked_for() {
    let output = shop().run(&["--fields", "number,status", "history", "tienda", "api"]);
    assert_eq!(
        json_of(&output),
        serde_json::json!([
            { "number": 2, "status": "failed" },
            { "number": 1, "status": "active" }
        ])
    );
}

#[test]
fn it_should_say_on_stderr_that_there_are_more_incidents() {
    let output = shop().run(&["--json", "incidents", "tienda", "api", "-n", "1"]);
    assert_eq!(failure_of(&output)["notice"]["more"], "--limit 0");
}

#[test]
fn it_should_keep_the_answer_whole_on_stdout_when_it_is_cut() {
    let output = shop().run(&["--json", "incidents", "tienda", "api", "-n", "1"]);
    assert_eq!(json_of(&output).as_array().map(Vec::len), Some(1));
}

#[test]
fn it_should_name_the_service_of_each_incident_of_a_project() {
    let output = shop().run(&["--json", "incidents", "tienda"]);
    assert_eq!(json_of(&output)[0]["service"], "api");
}

#[test]
fn it_should_say_which_command_follows_a_finding() {
    let output = shop().run(&["--json", "diagnose", "tienda", "api"]);
    assert_eq!(
        json_of(&output)["diagnosis"]["findings"][0]["next"]["command"],
        "fundaia logs tienda api --deployment 2"
    );
}

#[test]
fn it_should_bring_the_log_of_the_step_that_failed_as_evidence() {
    let output = shop().run(&["--json", "diagnose", "tienda", "api", "--evidence"]);
    assert_eq!(
        json_of(&output)["evidence"]["log"]["lines"][0]["message"],
        "missing script: build"
    );
}

#[test]
fn it_should_answer_a_failed_deployment_with_the_lines_that_explain_it() {
    let output = shop().run(&["--json", "deploy", "tienda", "api"]);
    assert_eq!(json_of(&output)["log"]["step"], "build");
}

#[test]
fn it_should_still_leave_eleven_when_the_deployment_failed() {
    let output = shop().run(&["--json", "deploy", "tienda", "api"]);
    assert_eq!(output.status.code(), Some(11));
}

#[test]
fn it_should_answer_the_same_when_it_remembers_the_way() {
    let desk = Desk::named("same");
    let instance = shop();
    let arguments = ["--json", "logs", "tienda", "api"];
    let first = stdout_of(&instance.run_remembering(&desk.config(), &arguments));
    let second = stdout_of(&instance.run_remembering(&desk.config(), &arguments));
    assert_eq!(first, second);
}

#[test]
fn it_should_ask_nothing_twice_when_it_remembers_the_way() {
    let desk = Desk::named("twice");
    let instance = shop();
    let arguments = ["--json", "logs", "tienda", "api"];
    instance.run_remembering(&desk.config(), &arguments);
    instance.run_remembering(&desk.config(), &arguments);
    assert_eq!(instance.asked().len(), 8);
}

#[test]
fn it_should_deploy_once_when_it_remembers_the_way() {
    let desk = Desk::named("once");
    let instance = shop();
    instance.run_remembering(&desk.config(), &["--json", "logs", "tienda", "api"]);
    instance.run_remembering(&desk.config(), &["--json", "deploy", "tienda", "api"]);
    let deployed = instance
        .asked()
        .into_iter()
        .filter(|request| request.starts_with("POST"))
        .count();
    assert_eq!(deployed, 1);
}

#[test]
fn it_should_never_write_the_token_down_with_the_way() {
    let desk = Desk::named("token");
    shop().run_remembering(&desk.config(), &["--json", "logs", "tienda", "api"]);
    let memory = desk.memory();
    assert!(memory.contains("prj_tienda000001") && !memory.contains("fdi_test_token"));
}

#[test]
fn it_should_remember_nothing_of_a_command_that_failed() {
    let desk = Desk::named("failed");
    let refusing = FakeInstance::start(vec![answered(
        "GET",
        "/api/infra/projects",
        403,
        r#"{ "error": "forbidden", "message": "no" }"#,
    )]);
    refusing.run_remembering(&desk.config(), &["--json", "services", "tienda"]);
    assert_eq!(desk.memory(), "");
}

#[test]
fn it_should_end_quietly_when_nobody_reads_the_rest() {
    assert_eq!(cut_short(Path::new(env!("CARGO_BIN_EXE_fundaia"))), "");
}

fn cut_short(program: &Path) -> String {
    let mut child = Command::new(program)
        .args(["schema", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary this test suite was built alongside runs");
    drop(child.stdout.take());
    let output = child.wait_with_output().expect("the command ends");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn it_should_not_take_the_address_of_a_webhook_for_the_instance() {
    let instance = shop();
    instance.run(&["webhook", "add", "tienda", "https://hooks.example.test/x"]);
    assert_eq!(
        instance.body_of("POST", "/api/infra/projects/prj_tienda000001/webhooks")["url"],
        "https://hooks.example.test/x"
    );
}

#[test]
fn it_should_change_the_name_of_a_monitor_and_nothing_else() {
    let instance = shop();
    instance.run(&["monitors", "edit", "tienda", "web", "--name", "nuevo"]);
    assert_eq!(
        instance.body_of("PATCH", "/api/infra/projects/prj_tienda000001/monitors/web"),
        serde_json::json!({ "name": "nuevo" })
    );
}

#[test]
fn it_should_rename_the_environment_it_names_and_not_the_one_it_works_in() {
    let instance = shop();
    instance.run(&[
        "--env",
        "production",
        "env",
        "rename",
        "tienda",
        "staging",
        "pruebas",
    ]);
    assert!(instance
        .request(
            "PATCH",
            "/api/infra/projects/prj_tienda000001/environments/staging"
        )
        .is_some());
}
