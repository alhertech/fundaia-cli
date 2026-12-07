mod support;

use support::{answered, json_of, route, stdout_of, FakeInstance};

const WORKSPACES: &str = r#"{ "workspaces": [
    { "id": "wsp_1", "name": "Clínica Norte", "slug": "clinica-norte", "role": "admin" },
    { "id": "wsp_2", "name": "Tienda Sur", "slug": "tienda-sur", "role": "member" }
] }"#;

const INVOICES: &str = r#"{
    "documents": [
        { "id": "fdc_3", "kind": "invoice", "number": "FA-2026-0003",
          "issuedAt": "2026-11-16T10:00:00.000Z", "paidAt": "2026-11-16T10:00:05.000Z",
          "customer": { "name": "Clínica Norte, S.L.", "email": "facturas@clinica.example.test",
                        "line1": "Calle Mayor 1", "line2": null, "postalCode": "28001", "city": "Madrid",
                        "state": null, "country": "ES", "taxId": { "type": "es_cif", "value": "B12345678" } },
          "lines": [ { "description": "Plan Hobby", "quantity": 1, "baseMicros": 10000000, "vatMicros": 2100000,
                       "vatRatePercent": 21, "periodStart": "2026-11-01T00:00:00.000Z",
                       "periodEnd": "2026-12-01T00:00:00.000Z" } ],
          "baseMicros": 10000000, "vatMicros": 2100000, "totalMicros": 12100000, "currency": "eur",
          "taxTreatment": "domestic", "pdfUrl": "https://pay.example.test/invoice/fdc_3.pdf",
          "correctsDocumentId": null, "correctionReason": null, "replacedByDocumentId": null,
          "emailedAt": "2026-11-16T10:01:00.000Z", "archived": true },
        { "id": "fdc_1", "kind": "invoice", "number": "FA-2026-0001",
          "issuedAt": "2026-10-01T08:00:00.000Z", "paidAt": "2026-10-01T08:00:05.000Z",
          "customer": { "name": "Clínica Norte", "email": null, "line1": null, "line2": null, "postalCode": null,
                        "city": null, "state": null, "country": "ES", "taxId": null },
          "lines": [], "baseMicros": 10000000, "vatMicros": 2100000, "totalMicros": 12100000, "currency": "eur",
          "taxTreatment": "domestic", "pdfUrl": null, "correctsDocumentId": null, "correctionReason": null,
          "replacedByDocumentId": "fdc_3", "emailedAt": null, "archived": true }
    ],
    "nextCursor": "fdc_1"
}"#;

const QUEUED: &str = r#"{ "queued": true }"#;

const NOT_AN_ADMIN: &str =
    r#"{ "error": "forbidden", "message": "Solo un administrador del espacio puede hacer esto." }"#;

const DETAILS: &str = r#"{ "details": {
    "name": "Clínica Norte, S.L.", "email": "facturas@clinica.example.test", "line1": "Calle Mayor 1",
    "line2": null, "postalCode": "28001", "city": "Madrid", "state": "Madrid", "country": "ES",
    "taxId": { "type": "es_cif", "value": "B12345678" }
} }"#;

const NO_DETAILS: &str = r#"{ "details": null }"#;

const CHANGED: &str = r#"{
    "details": { "name": "Clínica Norte, S.L.", "email": "facturas@clinica.example.test",
                 "line1": "Calle Mayor 1", "line2": null, "postalCode": "28001", "city": "Madrid",
                 "state": null, "country": "ES", "taxId": { "type": "es_cif", "value": "B12345678" } },
    "replacements": [ { "originalId": "fdc_1", "creditNoteNumber": "FA-2026-0004",
                        "replacementNumber": "FA-2026-0005" } ]
}"#;

const LEDGER: &str = r#"{
    "documents": [
        { "id": "fdc_3", "kind": "invoice", "number": "FA-2026-0003", "issuedAt": "2026-11-16T10:00:00.000Z",
          "paidAt": null, "customer": null, "lines": [], "baseMicros": 10000000, "vatMicros": 2100000,
          "totalMicros": 12100000, "currency": "eur", "taxTreatment": "domestic", "pdfUrl": null,
          "correctsDocumentId": null, "correctionReason": null, "replacedByDocumentId": null,
          "emailedAt": null, "archived": true }
    ],
    "fees": [ { "id": "fee_1", "kind": "payment_fee", "occurredAt": "2026-11-16T10:00:06.000Z",
                "description": "Stripe processing fees", "amountMicros": 420000, "vatMicros": 88200,
                "sourceId": "txn_1" } ],
    "totals": { "baseMicros": 10000000, "vatMicros": 2100000, "totalMicros": 12100000,
                "byTreatment": { "domestic": { "baseMicros": 10000000, "vatMicros": 2100000,
                                               "totalMicros": 12100000 } },
                "feesMicros": 420000, "feesVatMicros": 88200 },
    "pendingJobs": 2,
    "stuckJobs": []
}"#;

const NOT_THE_OWNER: &str =
    r#"{ "error": "forbidden", "message": "Solo quien administra la instancia ve el registro." }"#;

const INVOICES_PATH: &str = "/api/infra/workspaces/wsp%5F1/invoices";

const EMAIL_PATH: &str = "/api/infra/workspaces/wsp%5F1/invoices/fdc%5F3/email";

const DETAILS_PATH: &str = "/api/infra/workspaces/wsp%5F1/billing/details";

const LEDGER_PATH: &str = "/api/infra/invoicing/ledger";

const PUBLISH_PATH: &str = "/api/infra/invoicing/ledger/2026/publish";

fn instance_with(routes: Vec<support::Route>) -> FakeInstance {
    let mut all = vec![route("GET", "/api/infra/workspaces", WORKSPACES)];
    all.extend(routes);
    FakeInstance::start(all)
}

fn invoices_instance() -> FakeInstance {
    instance_with(vec![
        route("GET", INVOICES_PATH, INVOICES),
        route(
            "GET",
            "/api/infra/workspaces/wsp%5F2/invoices",
            r#"{ "documents": [], "nextCursor": null }"#,
        ),
        answered("POST", EMAIL_PATH, 202, QUEUED),
    ])
}

fn details_instance(details: &'static str) -> FakeInstance {
    instance_with(vec![
        route("GET", DETAILS_PATH, details),
        route("PUT", DETAILS_PATH, CHANGED),
    ])
}

fn ledger_instance() -> FakeInstance {
    instance_with(vec![
        route("GET", LEDGER_PATH, LEDGER),
        answered("POST", PUBLISH_PATH, 202, QUEUED),
    ])
}

const NEW_DETAILS: [&str; 15] = [
    "billing",
    "details",
    "set",
    "--name",
    "Clínica Norte, S.L.",
    "--email",
    "facturas@clinica.example.test",
    "--line1",
    "Calle Mayor 1",
    "--postal-code",
    "28001",
    "--city",
    "Madrid",
    "--country",
    "ES",
];

fn set_details(instance: &FakeInstance, extra: &[&str]) -> std::process::Output {
    let mut arguments = NEW_DETAILS.to_vec();
    arguments.extend_from_slice(extra);
    instance.run(&arguments)
}

#[test]
fn it_should_list_the_invoices_by_their_number() {
    let instance = invoices_instance();
    assert!(stdout_of(&instance.run(&["billing", "invoices"])).contains("FA-2026-0003"));
}

#[test]
fn it_should_say_an_invoice_with_a_replacement_was_replaced() {
    let instance = invoices_instance();
    assert!(stdout_of(&instance.run(&["billing", "invoices"])).contains("sustituida"));
}

#[test]
fn it_should_say_how_to_ask_for_the_next_page_of_invoices() {
    let instance = invoices_instance();
    assert!(stdout_of(&instance.run(&["billing", "invoices"])).contains("--cursor fdc_1"));
}

#[test]
fn it_should_ask_for_the_page_after_the_cursor() {
    let instance = invoices_instance();
    instance.run(&["billing", "invoices", "--limit", "5", "--cursor", "fdc_1"]);
    assert_eq!(
        instance
            .request("GET", INVOICES_PATH)
            .map(|request| request.query),
        Some("limit=5&cursor=fdc%5F1".to_owned())
    );
}

#[test]
fn it_should_list_the_invoices_of_the_workspace_named() {
    let instance = invoices_instance();
    instance.run(&["billing", "invoices", "--workspace", "tienda-sur"]);
    assert!(instance
        .request("GET", "/api/infra/workspaces/wsp%5F2/invoices")
        .is_some());
}

#[test]
fn it_should_hand_over_the_invoices_as_the_server_sent_them_in_json() {
    let instance = invoices_instance();
    assert_eq!(
        json_of(&instance.run(&["--json", "billing", "invoices"]))["documents"][0]["pdfUrl"],
        "https://pay.example.test/invoice/fdc_3.pdf"
    );
}

#[test]
fn it_should_send_an_invoice_again_with_a_post() {
    let instance = invoices_instance();
    instance.run(&["billing", "invoice", "email", "fdc_3"]);
    assert!(instance.request("POST", EMAIL_PATH).is_some());
}

#[test]
fn it_should_print_nothing_in_json_after_sending_an_invoice_again() {
    let instance = invoices_instance();
    let output = instance.run(&["--json", "billing", "invoice", "email", "fdc_3"]);
    assert_eq!(stdout_of(&output), "");
}

#[test]
fn it_should_exit_forbidden_when_a_member_sends_an_invoice_again() {
    let instance = instance_with(vec![answered("POST", EMAIL_PATH, 403, NOT_AN_ADMIN)]);
    let output = instance.run(&["billing", "invoice", "email", "fdc_3"]);
    assert_eq!(output.status.code(), Some(6));
}

#[test]
fn it_should_show_the_tax_id_of_the_billing_details() {
    let instance = details_instance(DETAILS);
    assert!(stdout_of(&instance.run(&["billing", "details"])).contains("B12345678 (es_cif)"));
}

#[test]
fn it_should_say_a_workspace_has_no_billing_details() {
    let instance = details_instance(NO_DETAILS);
    assert!(stdout_of(&instance.run(&["billing", "details"])).contains("Sin datos de facturación"));
}

#[test]
fn it_should_hand_over_the_billing_details_as_the_server_sent_them_in_json() {
    let instance = details_instance(NO_DETAILS);
    assert_eq!(
        json_of(&instance.run(&["--json", "billing", "details"])),
        serde_json::json!({ "details": null })
    );
}

#[test]
fn it_should_put_the_new_billing_details_whole() {
    let instance = details_instance(DETAILS);
    set_details(&instance, &[]);
    assert_eq!(
        instance.body_of("PUT", DETAILS_PATH),
        serde_json::json!({
            "name": "Clínica Norte, S.L.", "email": "facturas@clinica.example.test",
            "line1": "Calle Mayor 1", "line2": null, "postalCode": "28001", "city": "Madrid",
            "state": null, "country": "ES", "taxId": null
        })
    );
}

#[test]
fn it_should_refuse_to_replace_invoices_without_yes_when_nobody_can_answer() {
    let instance = details_instance(DETAILS);
    let output = set_details(&instance, &["--replace", "fdc_1"]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn it_should_change_nothing_when_replacing_is_refused() {
    let instance = details_instance(DETAILS);
    set_details(&instance, &["--replace", "fdc_1"]);
    assert!(instance.request("PUT", DETAILS_PATH).is_none());
}

#[test]
fn it_should_send_the_invoices_to_replace_with_yes() {
    let instance = details_instance(DETAILS);
    set_details(&instance, &["--replace", "fdc_1", "--yes"]);
    assert_eq!(
        instance.body_of("PUT", DETAILS_PATH)["replaceDocumentIds"],
        serde_json::json!(["fdc_1"])
    );
}

#[test]
fn it_should_show_the_number_of_each_new_invoice() {
    let instance = details_instance(DETAILS);
    let output = set_details(&instance, &["--replace", "fdc_1", "--yes"]);
    assert!(stdout_of(&output).contains("FA-2026-0005"));
}

#[test]
fn it_should_hand_over_the_replacements_as_the_server_sent_them_in_json() {
    let instance = details_instance(DETAILS);
    let mut arguments = vec!["--json"];
    arguments.extend_from_slice(&NEW_DETAILS);
    arguments.extend_from_slice(&["--replace", "fdc_1", "--yes"]);
    assert_eq!(
        json_of(&instance.run(&arguments))["replacements"][0]["creditNoteNumber"],
        "FA-2026-0004"
    );
}

#[test]
fn it_should_show_the_total_of_the_ledger() {
    let instance = ledger_instance();
    let output = instance.run(&["billing", "ledger", "--year", "2026", "--quarter", "4"]);
    assert!(stdout_of(&output).contains("12,10 €"));
}

#[test]
fn it_should_ask_for_the_ledger_of_the_quarter() {
    let instance = ledger_instance();
    instance.run(&["billing", "ledger", "--year", "2026", "--quarter", "4"]);
    assert_eq!(
        instance
            .request("GET", LEDGER_PATH)
            .map(|request| request.query),
        Some("year=2026&quarter=4".to_owned())
    );
}

#[test]
fn it_should_hand_over_the_ledger_as_the_server_sent_it_in_json() {
    let instance = ledger_instance();
    let output = instance.run(&["--json", "billing", "ledger", "--year", "2026"]);
    assert_eq!(json_of(&output)["pendingJobs"], 2);
}

#[test]
fn it_should_publish_the_ledger_of_the_year() {
    let instance = ledger_instance();
    instance.run(&["billing", "ledger", "--year", "2026", "--publish"]);
    assert!(instance.request("POST", PUBLISH_PATH).is_some());
}

#[test]
fn it_should_not_read_the_ledger_when_publishing_it() {
    let instance = ledger_instance();
    instance.run(&["billing", "ledger", "--year", "2026", "--publish"]);
    assert!(instance.request("GET", LEDGER_PATH).is_none());
}

#[test]
fn it_should_exit_forbidden_when_someone_else_asks_for_the_ledger() {
    let instance = instance_with(vec![answered("GET", LEDGER_PATH, 403, NOT_THE_OWNER)]);
    let output = instance.run(&["billing", "ledger", "--year", "2026"]);
    assert_eq!(output.status.code(), Some(6));
}

#[test]
fn it_should_publish_the_effect_of_every_billing_command_in_the_schema() {
    let instance = FakeInstance::start(Vec::new());
    let schema = json_of(&instance.run(&["--json", "schema"]));
    let effects: Vec<(String, String)> = schema["commands"]
        .as_array()
        .map(|commands| {
            commands
                .iter()
                .filter(|command| {
                    command["path"]
                        .as_str()
                        .is_some_and(|path| path.starts_with("billing"))
                })
                .map(|command| {
                    (
                        command["path"].as_str().unwrap_or_default().to_owned(),
                        command["effect"].as_str().unwrap_or_default().to_owned(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        effects,
        [
            ("billing", "reads"),
            ("billing invoices", "reads"),
            ("billing invoice", "reads"),
            ("billing invoice email", "writes"),
            ("billing details", "reads"),
            ("billing details set", "writes"),
            ("billing details link", "writes"),
            ("billing ledger", "writes"),
        ]
        .map(|(path, effect)| (path.to_owned(), effect.to_owned()))
        .to_vec()
    );
}

const LINK_PATH: &str = "/api/infra/workspaces/wsp%5F1/billing/details/link";

const LINK_EMAIL_PATH: &str = "/api/infra/workspaces/wsp%5F1/billing/details/link/email";

const LINK: &str = r#"{ "url": "https://infrastructure.example.test/facturacion/datos/bw1.1.wsp_1.t2kx3c.firma",
                       "expiresAt": "2026-12-17T10:00:00.000Z" }"#;

const LINK_EMAIL: &str = r#"{ "url": "https://infrastructure.example.test/facturacion/datos/bw1.1.wsp_1.t2kx3c.firma",
                             "expiresAt": "2026-12-17T10:00:00.000Z", "to": "ana@empresa.example",
                             "subject": "Datos de facturación de Clínica Norte en Fundaia",
                             "text": "Para emitir tus facturas de Fundaia a nombre de tu empresa, rellena aquí tus datos." }"#;

const PENDING: &str = r#"{ "details": null, "replacements": [],
    "pending": { "emailedTo": "facturas@clinica.example.test",
                 "message": "Estamos comprobando tu NIF-IVA en VIES. Cuando esté, guardamos los datos nuevos." } }"#;

fn link_instance() -> FakeInstance {
    instance_with(vec![
        route("POST", LINK_PATH, LINK),
        route("GET", LINK_EMAIL_PATH, LINK_EMAIL),
        route("POST", LINK_EMAIL_PATH, LINK_EMAIL),
    ])
}

#[test]
fn it_should_print_the_link_of_the_workspace() {
    let instance = link_instance();
    let output = instance.run(&["billing", "details", "link"]);
    assert!(stdout_of(&output).contains("/facturacion/datos/bw1.1.wsp_1.t2kx3c.firma"));
}

#[test]
fn it_should_send_nothing_when_it_only_prints_the_link() {
    let instance = link_instance();
    instance.run(&["billing", "details", "link"]);
    assert!(instance.request("POST", LINK_EMAIL_PATH).is_none());
}

#[test]
fn it_should_print_the_email_it_would_send_in_a_preview() {
    let instance = link_instance();
    let output = instance.run(&[
        "billing",
        "details",
        "link",
        "--email",
        "ana@empresa.example",
        "--preview",
    ]);
    assert!(stdout_of(&output).contains("Datos de facturación de Clínica Norte en Fundaia"));
}

#[test]
fn it_should_send_nothing_in_a_preview() {
    let instance = link_instance();
    instance.run(&[
        "billing",
        "details",
        "link",
        "--email",
        "ana@empresa.example",
        "--preview",
    ]);
    assert!(instance.request("POST", LINK_EMAIL_PATH).is_none());
}

#[test]
fn it_should_refuse_to_send_the_link_without_yes_when_nobody_can_answer() {
    let instance = link_instance();
    let output = instance.run(&[
        "billing",
        "details",
        "link",
        "--email",
        "ana@empresa.example",
    ]);
    assert_eq!(output.status.code(), Some(4));
}

#[test]
fn it_should_send_the_link_to_the_address_given_with_yes() {
    let instance = link_instance();
    instance.run(&[
        "billing",
        "details",
        "link",
        "--email",
        "ana@empresa.example",
        "--yes",
    ]);
    assert_eq!(
        instance.body_of("POST", LINK_EMAIL_PATH),
        serde_json::json!({ "to": "ana@empresa.example" })
    );
}

#[test]
fn it_should_exit_forbidden_when_someone_else_asks_for_the_link() {
    let instance = instance_with(vec![answered("POST", LINK_PATH, 403, NOT_THE_OWNER)]);
    let output = instance.run(&["billing", "details", "link"]);
    assert_eq!(output.status.code(), Some(6));
}

fn pending_instance() -> FakeInstance {
    instance_with(vec![
        route("GET", DETAILS_PATH, NO_DETAILS),
        answered("PUT", DETAILS_PATH, 202, PENDING),
    ])
}

#[test]
fn it_should_print_the_vies_message_when_the_details_wait() {
    let instance = pending_instance();
    let output = set_details(&instance, &[]);
    assert!(stdout_of(&output).contains("Estamos comprobando tu NIF-IVA en VIES"));
}

#[test]
fn it_should_exit_well_when_the_details_wait_for_vies() {
    let instance = pending_instance();
    let output = set_details(&instance, &[]);
    assert_eq!(output.status.code(), Some(0));
}
