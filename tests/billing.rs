use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

const WORKSPACES: &str = r#"{ "workspaces": [
    { "id": "wsp_1", "name": "Clínica Norte", "slug": "clinica-norte", "role": "admin" }
] }"#;

const CATALOGUE: &str = r#"{
    "plans": [
        { "key": "hobby", "name": "Hobby", "monthlyCents": 1000, "includedCents": 1000,
          "memoryMbPerService": 2048, "cpusPerService": 2, "replicasPerService": 2,
          "volumeMbCeiling": 20480, "selfServe": true, "customPlanId": null },
        { "key": "pro", "name": "Pro", "monthlyCents": 3000, "includedCents": 3000,
          "memoryMbPerService": 6144, "cpusPerService": 6, "replicasPerService": 4,
          "volumeMbCeiling": 153600, "selfServe": true, "customPlanId": null }
    ],
    "creditPacks": [], "selling": true, "seatsAvailable": true,
    "prices": { "version": 3, "memoryMicrosPerGibMonth": 10000000, "cpuMicrosPerVcpuMonth": 20000000,
                "volumeMicrosPerGibMonth": 150000, "egressMicrosPerGib": 50000 }
}"#;

const BILLING: &str = r#"{
    "workspaceId": "wsp_1", "standing": "active", "subscribed": true, "governed": true,
    "plan": { "key": "hobby", "name": "Hobby", "monthlyCents": 1000, "includedCents": 1000,
              "memoryMbPerService": 2048, "cpusPerService": 2, "replicasPerService": 2,
              "volumeMbCeiling": 20480, "selfServe": true, "customPlanId": null },
    "periodStart": "2026-10-31T23:00:00.000Z", "periodEnd": "2026-11-30T23:00:00.000Z",
    "accruedMicros": 14200000, "accruedCents": 1420, "includedCents": 1000, "monthlyCents": 1000,
    "overageCents": 420, "hardLimitCents": null, "warningPercent": null, "offeredCustomPlan": null,
    "services": [
        { "serviceEnvironmentId": "sen_1", "serviceName": "api", "costMicros": 9100000,
          "memoryMibSeconds": 1327104000, "cpuMillis": 90000000, "volumeMibSeconds": 0,
          "egressBytes": 1610612736, "agentCostMicros": 0 }
    ],
    "daily": [],
    "storage": { "committedMb": 5120, "usedBytes": 1288490188, "occupancyPercent": 24,
                 "ceilingMb": 20480, "overageMb": 0, "overageMicros": 0, "planKey": "hobby" }
}"#;

const COSTS: &str = r#"{
    "workspaceId": "wsp_1", "billed": true, "planName": "Hobby",
    "window": { "from": "2026-10-31T23:00:00.000Z", "to": "2026-11-30T23:00:00.000Z", "kind": "billing-period" },
    "forecast": { "spentMicros": 14200000, "projectedMicros": 21000000, "remainingMicros": 6800000,
                  "dailyRateMicros": 700000, "observedHours": 168, "hoursLeft": 240, "confidence": "high",
                  "note": null, "includedMicros": 10000000, "beyondPlanMicros": 11000000,
                  "projectedBillMicros": 21000000, "exhaustsIncludedAt": null },
    "projects": [], "services": []
}"#;

const CUSTOM_PLAN: &str = r#"{ "id": "cpl_1", "workspaceId": "wsp_1", "workspaceName": "Clínica Norte",
    "name": "Clínica", "monthlyCents": 4550, "includedCents": 4500, "memoryMbPerService": 4096,
    "cpusPerService": 4, "replicasPerService": 3, "volumeMbCeiling": 102400, "status": "offered",
    "createdAt": "2026-11-16T10:00:00.000Z", "offerExpiresAt": "2026-11-23T10:00:00.000Z",
    "paymentUrl": "https://panel.example.test/pagar/tok_norte" }"#;

const PRICE_LOCKED: &str = r#"{ "error": "conflict",
    "message": "Este plan ya está contratado: su precio no cambia. Crea otro y ofrécelo." }"#;

struct Route {
    method: &'static str,
    path: &'static str,
    status: u16,
    body: &'static str,
}

fn route(method: &'static str, path: &'static str, body: &'static str) -> Route {
    Route {
        method,
        path,
        status: 200,
        body,
    }
}

#[derive(Clone)]
struct Recorded {
    method: String,
    path: String,
    authorised: bool,
    body: String,
}

struct FakeInstance {
    url: String,
    requests: Arc<Mutex<Vec<Recorded>>>,
}

impl FakeInstance {
    fn start(routes: Vec<Route>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port is free");
        let url = format!(
            "http://{}",
            listener.local_addr().expect("the listener has an address")
        );
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&requests);
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                serve(stream, &routes, &recorded).expect("the fake instance answers every request");
            }
        });
        Self { url, requests }
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.run_as(&["--token", "fdi_test_token"], arguments)
    }

    fn run_without_token(&self, arguments: &[&str]) -> Output {
        self.run_as(&[], arguments)
    }

    fn run_as(&self, credentials: &[&str], arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_fundaia"))
            .args(["--url", &self.url])
            .args(credentials)
            .args(arguments)
            .env("FUNDAIA_CONFIG", "/nonexistent/fundaia-billing/config.toml")
            .env("FUNDAIA_NO_UPDATE_CHECK", "1")
            .env("FUNDAIA_NO_SELF_UPDATE", "1")
            .env_remove("FUNDAIA_URL")
            .env_remove("FUNDAIA_TOKEN")
            .env_remove("FUNDAIA_PROFILE")
            .env_remove("FUNDAIA_JSON")
            .output()
            .expect("the binary this test suite was built alongside runs")
    }

    fn request(&self, method: &str, path: &str) -> Option<Recorded> {
        self.requests
            .lock()
            .expect("no test thread panicked holding the log")
            .iter()
            .find(|request| request.method == method && request.path == path)
            .cloned()
    }

    fn body_of(&self, method: &str, path: &str) -> serde_json::Value {
        self.request(method, path)
            .and_then(|request| serde_json::from_str(&request.body).ok())
            .unwrap_or(serde_json::Value::Null)
    }
}

fn serve(
    mut stream: TcpStream,
    routes: &[Route],
    recorded: &Mutex<Vec<Recorded>>,
) -> std::io::Result<()> {
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default();
    let path = target.split('?').next().unwrap_or_default().to_owned();

    let mut length = 0;
    let mut authorised = false;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        if header.trim().is_empty() {
            break;
        }
        let lower = header.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
        if lower.starts_with("authorization: bearer ") {
            authorised = true;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;

    recorded
        .lock()
        .expect("no test thread panicked holding the log")
        .push(Recorded {
            method: method.clone(),
            path: path.clone(),
            authorised,
            body: String::from_utf8_lossy(&body).into_owned(),
        });

    let (status, answer) = routes
        .iter()
        .find(|route| route.method == method && route.path == path)
        .map_or(
            (
                404,
                r#"{ "error": "not_found", "message": "there is nothing there" }"#,
            ),
            |route| (route.status, route.body),
        );
    let response = format!(
        "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
        answer.len()
    );
    stream.write_all(response.as_bytes())
}

fn stdout_of(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn json_of(output: &Output) -> serde_json::Value {
    serde_json::from_str(stdout_of(output).trim()).unwrap_or(serde_json::Value::Null)
}

fn custom_plan_instance(status: u16, body: &'static str) -> FakeInstance {
    FakeInstance::start(vec![
        route("GET", "/api/infra/workspaces", WORKSPACES),
        route("POST", "/api/infra/custom-plans", CUSTOM_PLAN),
        Route {
            method: "PATCH",
            path: "/api/infra/custom-plans/cpl_1",
            status,
            body,
        },
        route("DELETE", "/api/infra/custom-plans/cpl_1", CUSTOM_PLAN),
        route("POST", "/api/infra/custom-plans/cpl_1/renewal", CUSTOM_PLAN),
        route("GET", "/api/infra/custom-plans", r#"{ "plans": [] }"#),
    ])
}

fn billing_instance() -> FakeInstance {
    FakeInstance::start(vec![
        route("GET", "/api/infra/workspaces", WORKSPACES),
        route("GET", "/api/infra/workspaces/wsp_1/billing", BILLING),
        route("GET", "/api/infra/workspaces/wsp_1/costs", COSTS),
    ])
}

#[test]
fn it_should_list_the_plans_without_signing_in() {
    let instance = FakeInstance::start(vec![route("GET", "/api/infra/plans", CATALOGUE)]);
    assert!(instance.run_without_token(&["plans"]).status.success());
}

#[test]
fn it_should_ask_for_the_plans_without_a_token() {
    let instance = FakeInstance::start(vec![route("GET", "/api/infra/plans", CATALOGUE)]);
    instance.run_without_token(&["plans"]);
    assert!(instance
        .request("GET", "/api/infra/plans")
        .is_some_and(|request| !request.authorised));
}

#[test]
fn it_should_show_the_unit_price_of_egress() {
    let instance = FakeInstance::start(vec![route("GET", "/api/infra/plans", CATALOGUE)]);
    assert!(stdout_of(&instance.run(&["plans"])).contains("0,05 €/GB, de lo que sale a internet"));
}

#[test]
fn it_should_hand_over_the_catalogue_as_the_server_sent_it_in_json() {
    let instance = FakeInstance::start(vec![route("GET", "/api/infra/plans", CATALOGUE)]);
    assert_eq!(
        json_of(&instance.run(&["--json", "plans"]))["prices"]["egressMicrosPerGib"],
        50_000
    );
}

#[test]
fn it_should_show_the_overage_of_the_period() {
    let instance = billing_instance();
    let stdout = stdout_of(&instance.run(&["workspace", "billing"]));
    assert!(stdout.contains("4,20 €"));
}

#[test]
fn it_should_show_the_forecast_from_the_costs_route() {
    let instance = billing_instance();
    let stdout = stdout_of(&instance.run(&["workspace", "billing", "clinica-norte"]));
    assert!(stdout.contains("11,00 € de exceso sobre lo incluido"));
}

#[test]
fn it_should_show_the_egress_of_each_service() {
    let instance = billing_instance();
    let stdout = stdout_of(&instance.run(&["workspace", "billing"]));
    assert!(stdout.contains("1,5 GB"));
}

#[test]
fn it_should_hand_over_the_billing_as_the_server_sent_it_in_json() {
    let instance = billing_instance();
    assert_eq!(
        json_of(&instance.run(&["--json", "workspace", "billing"]))["overageCents"],
        420
    );
}

#[test]
fn it_should_send_the_monthly_fee_of_a_custom_plan_in_cents() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    instance.run(&[
        "plans",
        "custom",
        "create",
        "clinica-norte",
        "--name",
        "Clínica",
        "--monthly",
        "45,50",
        "--included",
        "45",
    ]);
    assert_eq!(
        instance.body_of("POST", "/api/infra/custom-plans")["monthlyCents"],
        4_550
    );
}

#[test]
fn it_should_create_a_custom_plan_for_the_workspace_named_by_its_slug() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    instance.run(&[
        "plans",
        "custom",
        "create",
        "clinica-norte",
        "--name",
        "Clínica",
        "--monthly",
        "45",
        "--included",
        "45",
    ]);
    assert_eq!(
        instance.body_of("POST", "/api/infra/custom-plans")["workspaceId"],
        "wsp_1"
    );
}

#[test]
fn it_should_pass_the_id_of_a_workspace_this_account_is_not_in() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    instance.run(&[
        "plans",
        "custom",
        "create",
        "wsp_client",
        "--name",
        "Clínica",
        "--monthly",
        "45",
        "--included",
        "45",
    ]);
    assert_eq!(
        instance.body_of("POST", "/api/infra/custom-plans")["workspaceId"],
        "wsp_client"
    );
}

#[test]
fn it_should_refuse_a_workspace_name_this_account_cannot_see() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    let output = instance.run(&[
        "plans",
        "custom",
        "create",
        "otra-clinica",
        "--name",
        "Clínica",
        "--monthly",
        "45",
        "--included",
        "45",
    ]);
    assert_eq!(output.status.code(), Some(3));
}

#[test]
fn it_should_patch_only_the_limit_that_changed() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    instance.run(&["plans", "custom", "update", "cpl_1", "--replicas", "3"]);
    assert_eq!(
        instance.body_of("PATCH", "/api/infra/custom-plans/cpl_1"),
        serde_json::json!({ "replicasPerService": 3 })
    );
}

#[test]
fn it_should_exit_with_a_conflict_when_a_subscribed_plans_price_changes() {
    let instance = custom_plan_instance(409, PRICE_LOCKED);
    let output = instance.run(&["plans", "custom", "update", "cpl_1", "--monthly", "50"]);
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn it_should_refuse_an_update_with_nothing_to_change_before_calling() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    let output = instance.run(&["plans", "custom", "update", "cpl_1"]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn it_should_archive_a_custom_plan_with_a_delete() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    instance.run(&["plans", "custom", "archive", "cpl_1"]);
    assert!(instance
        .request("DELETE", "/api/infra/custom-plans/cpl_1")
        .is_some());
}

#[test]
fn it_should_hand_over_the_custom_plans_as_the_server_sent_them_in_json() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    assert_eq!(
        json_of(&instance.run(&["--json", "plans", "custom", "list"])),
        serde_json::json!({ "plans": [] })
    );
}

#[test]
fn it_should_print_the_payment_link_of_a_created_plan() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    let output = instance.run(&[
        "plans",
        "custom",
        "create",
        "clinica-norte",
        "--name",
        "Clínica",
        "--monthly",
        "45",
        "--included",
        "45",
    ]);
    assert!(
        stdout_of(&output).contains("Enlace de pago: https://panel.example.test/pagar/tok_norte")
    );
}

#[test]
fn it_should_renew_a_custom_plan_with_a_post_to_its_renewal() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    instance.run(&["plans", "custom", "renew", "cpl_1"]);
    assert!(instance
        .request("POST", "/api/infra/custom-plans/cpl_1/renewal")
        .is_some());
}

#[test]
fn it_should_say_until_when_a_renewed_plan_is_valid() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    let output = instance.run(&["plans", "custom", "renew", "cpl_1"]);
    assert!(stdout_of(&output).contains("Válido hasta el 23 nov 2026."));
}

#[test]
fn it_should_hand_over_the_renewed_plan_as_the_server_sent_it_in_json() {
    let instance = custom_plan_instance(200, CUSTOM_PLAN);
    assert_eq!(
        json_of(&instance.run(&["--json", "plans", "custom", "renew", "cpl_1"]))["offerExpiresAt"],
        "2026-11-23T10:00:00.000Z"
    );
}
