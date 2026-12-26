mod support;

use support::{route, stdout_of, FakeInstance};

const PROJECTS: &str =
    r#"{ "projects": [{ "id": "prj_tienda000001", "slug": "tienda", "name": "Tienda" }] }"#;
const SERVICES: &str = r#"{ "services": [
    { "id": "sve_api000000001", "serviceId": "svc_api000000001", "name": "API", "slug": "api", "kind": "application", "state": "active" }
] }"#;
const DEPLOYMENTS: &str = r#"{ "deployments": [
    { "id": "dep_bueno0000001", "number": 1, "status": "active", "trigger": "manual", "createdAt": "2026-12-24T10:00:00Z" }
] }"#;
const VARIABLES: &str = r#"{ "variables": [] }"#;
const STARTED: &str =
    r#"{ "scan": { "id": "scn_1", "status": "running", "startedAt": "2026-12-25T10:00:00Z" } }"#;
const FAILED: &str = r#"{ "scan": { "id": "scn_1", "status": "failed", "failureMessage": "no space", "startedAt": "2026-12-25T10:00:00Z" } }"#;
const CLEAN: &str =
    r#"{ "scan": { "id": "scn_1", "status": "clean", "startedAt": "2026-12-25T10:00:00Z" } }"#;

fn shop(scanned: &'static str) -> FakeInstance {
    FakeInstance::start(vec![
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
            "GET",
            "/api/infra/services/sve_api000000001/variables",
            VARIABLES,
        ),
        route(
            "POST",
            "/api/infra/services/sve_api000000001/security-scans",
            STARTED,
        ),
        route("GET", "/api/infra/security-scans/scn_1", scanned),
    ])
}

fn exit_of(scanned: &'static str, arguments: &[&str]) -> Option<i32> {
    shop(scanned).run(arguments).status.code()
}

#[test]
fn it_should_leave_three_when_the_variable_to_seal_does_not_exist() {
    let arguments = [
        "variables",
        "seal",
        "tienda",
        "api",
        "NADA",
        "--confirm",
        "NADA",
    ];
    assert_eq!(exit_of(CLEAN, &arguments), Some(3));
}

#[test]
fn it_should_leave_three_when_the_variable_to_remove_does_not_exist() {
    assert_eq!(
        exit_of(CLEAN, &["variables", "unset", "tienda", "api", "NADA"]),
        Some(3)
    );
}

#[test]
fn it_should_leave_seven_when_there_is_no_deployment_to_cancel() {
    assert_eq!(exit_of(CLEAN, &["cancel", "tienda", "api"]), Some(7));
}

#[test]
fn it_should_not_say_a_deployment_is_running_when_there_is_none_to_cancel() {
    let output = shop(CLEAN).run(&["--json", "cancel", "tienda", "api"]);
    assert!(!String::from_utf8_lossy(&output.stderr).contains("hay un despliegue en curso"));
}

#[test]
fn it_should_leave_three_when_no_deployment_has_that_number() {
    let arguments = ["--json", "logs", "tienda", "api", "--deployment", "9"];
    assert_eq!(exit_of(CLEAN, &arguments), Some(3));
}

#[test]
fn it_should_leave_eleven_when_the_scan_it_waited_for_failed() {
    let arguments = ["security", "scan", "tienda", "api", "--wait"];
    assert_eq!(exit_of(FAILED, &arguments), Some(11));
}

#[test]
fn it_should_still_print_the_scan_that_failed() {
    let output = shop(FAILED).run(&["--json", "security", "scan", "tienda", "api", "--wait"]);
    assert!(stdout_of(&output).contains("no space"));
}

#[test]
fn it_should_leave_zero_when_the_scan_ends_clean() {
    let arguments = ["security", "scan", "tienda", "api", "--wait"];
    assert_eq!(exit_of(CLEAN, &arguments), Some(0));
}
