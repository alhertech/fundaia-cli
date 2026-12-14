use std::io::{IsTerminal, Read};

use anyhow::{Context, Result};
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::dns::{DnsConnection, DnsDetection, DnsProviders};
use crate::api::models::{DnsCleanup, DnsRecordLine};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{sanitise, theme, time};

const CONNECTIONS_PAGE: &str = "/conexiones";

const LONGEST_TOKEN: u64 = 4096;

const ZONES_SHOWN: usize = 3;

pub fn print_cleanup(cleanup: &DnsCleanup) {
    for record in &cleanup.removed {
        println!(
            "  {} Borrado el registro DNS {}",
            theme::CHECK.style(theme::success()),
            described(record),
        );
    }

    for record in &cleanup.left {
        println!(
            "  {} Sigue apuntando a Fundaia. Bórralo en tu proveedor de DNS. Es {}",
            "!".style(theme::warning()),
            described(record).style(theme::strong()),
        );
    }
}

fn described(record: &DnsRecordLine) -> String {
    format!(
        "{} ({}) → {}",
        sanitise::plain(&record.host),
        sanitise::plain(&record.kind),
        sanitise::plain(&record.content),
    )
}

pub fn provider_name(provider: &str) -> String {
    match provider {
        "cloudflare" => "Cloudflare".to_owned(),
        other => sanitise::plain(other),
    }
}

pub async fn providers(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.dns_providers().await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    for line in provider_lines(&answer.body) {
        println!("{line}");
    }
    Ok(())
}

fn provider_lines(providers: &DnsProviders) -> Vec<String> {
    let Some(cloudflare) = providers.cloudflare.as_ref() else {
        return vec![format!(
            "  {}",
            "Esta instancia no crea registros en ningún proveedor de DNS.".style(theme::muted())
        )];
    };

    let how = if cloudflare.oauth {
        "con tu cuenta (autorizas en Cloudflare) o con un token de API"
    } else {
        "solo con un token de API, porque esta instancia no tiene OAuth con Cloudflare"
    };
    let mut lines = vec![format!(
        "  {}  {}",
        "Cloudflare".style(theme::strong()),
        how.style(theme::muted())
    )];
    if let Some(template) = cloudflare.token_template_url.as_deref() {
        lines.push(format!(
            "    {} {}",
            "La plantilla del token está en".style(theme::muted()),
            sanitise::plain(template).style(theme::accent())
        ));
    }
    lines.push(String::new());
    lines.push(format!(
        "  {}",
        "`fundaia dns connect cloudflare` la conecta.".style(theme::muted())
    ));
    lines
}

pub async fn detect(client: &ApiClient, host: &str, format: Format) -> Result<()> {
    let answer = client.detect_dns(host).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    for line in detection_lines(&answer.body) {
        println!("{line}");
    }
    Ok(())
}

fn detection_lines(detection: &DnsDetection) -> Vec<String> {
    let host = sanitise::plain(&detection.host);

    let Some(provider) = detection.provider.as_deref() else {
        return vec![
            format!(
                "  {} no está en un proveedor que Fundaia sepa manejar.",
                host.style(theme::strong())
            ),
            format!(
                "  {}",
                "Al añadir el dominio, crea tú el CNAME y el TXT que te indique en tu proveedor de DNS."
                    .style(theme::muted())
            ),
        ];
    };

    let provider = provider_name(provider);
    let zone = detection
        .zone
        .as_deref()
        .map(|zone| format!(" (zona {})", sanitise::plain(zone)))
        .unwrap_or_default();
    let mut lines = vec![format!(
        "  {} está en {provider}{zone}.",
        host.style(theme::strong())
    )];

    match detection.connection.as_ref() {
        Some(connection) => {
            lines.push(format!(
                "  {} Tu conexión \"{}\" llega a esa zona ({}).",
                theme::CHECK.style(theme::success()),
                sanitise::plain(&connection.account_name),
                sanitise::plain(&connection.id).style(theme::muted()),
            ));
            lines.push(format!(
                "  {}",
                format!(
                    "`fundaia domains add <proyecto> <servicio> {host} --auto` crea los registros por ti."
                )
                .style(theme::muted())
            ));
        }
        None => {
            lines.push(format!(
                "  {} Ninguna de tus conexiones llega a esa zona.",
                "!".style(theme::warning())
            ));
            lines.push(format!(
                "  {}",
                "Conecta la cuenta que la tiene con `fundaia dns connect cloudflare`, o crea los registros a mano."
                    .style(theme::muted())
            ));
        }
    }

    if !detection.existing.is_empty() {
        lines.push(String::new());
        lines.push(format!("  Hoy {host} ya tiene estos registros."));
        for record in &detection.existing {
            lines.push(format!(
                "    {}  {:<6} {}",
                theme::ARROW.style(theme::muted()),
                sanitise::plain(&record.kind),
                sanitise::plain(&record.content).style(theme::accent()),
            ));
        }
        lines.push(format!(
            "  {}",
            "Con --auto no se toca, así que queda como conflicto hasta que lo reemplaces con `fundaia domains automate <id> --replace`."
                .style(theme::muted())
        ));
    }

    lines
}

pub async fn connections(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.dns_connections().await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let mut table = Table::new(&["cuenta", "proveedor", "método", "zonas", "último uso", "id"]);
    for connection in &answer.body.connections {
        table.push(vec![
            Cell::styled(sanitise::plain(&connection.account_name), theme::strong()),
            Cell::plain(provider_name(&connection.provider)),
            Cell::styled(method_name(&connection.method), theme::muted()),
            Cell::plain(zones_summary(&connection.zones)),
            Cell::styled(
                connection
                    .last_used_at
                    .as_deref()
                    .map_or_else(|| "nunca".to_owned(), time::when),
                theme::muted(),
            ),
            Cell::styled(sanitise::plain(&connection.id), theme::muted()),
        ]);
    }

    table.print_or(format_args!(
        "No tienes ninguna conexión de DNS. `fundaia dns connect cloudflare` conecta una."
    ));
    Ok(())
}

fn method_name(method: &str) -> String {
    match method {
        "oauth" => "OAuth".to_owned(),
        "token" => "token".to_owned(),
        other => sanitise::plain(other),
    }
}

fn zones_summary(zones: &[String]) -> String {
    if zones.is_empty() {
        return "ninguna".to_owned();
    }
    let shown: Vec<String> = zones
        .iter()
        .take(ZONES_SHOWN)
        .map(|zone| sanitise::plain(zone))
        .collect();
    match zones.len().saturating_sub(ZONES_SHOWN) {
        0 => shown.join(", "),
        rest => format!("{} y {rest} más", shown.join(", ")),
    }
}

pub async fn connect(
    client: &ApiClient,
    provider: &str,
    token_stdin: bool,
    format: Format,
) -> Result<()> {
    if token_stdin {
        connect_with_token(client, provider, format).await
    } else {
        connect_in_browser(client, format).await
    }
}

async fn connect_with_token(client: &ApiClient, provider: &str, format: Format) -> Result<()> {
    let token = read_token(format)?;
    let answer = client.connect_dns_with_token(provider, &token).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    for line in connected_lines(&answer.body) {
        println!("{line}");
    }
    Ok(())
}

fn read_token(format: Format) -> Result<String> {
    let stdin = std::io::stdin();
    let typed = if stdin.is_terminal() {
        if !format.is_json() {
            eprint!("  Token de API de Cloudflare (no se ve al escribir): ");
        }
        rpassword::read_password().context("no se pudo leer el token del teclado")?
    } else {
        let mut text = String::new();
        stdin
            .lock()
            .take(LONGEST_TOKEN + 1)
            .read_to_string(&mut text)
            .context("no se pudo leer el token de la entrada estándar")?;
        text
    };
    token_from(&typed)
}

fn token_from(typed: &str) -> Result<String> {
    let token = typed.trim();
    if token.is_empty() {
        return Err(Refused::invalid(
            "la entrada estándar no traía ningún token. Pásalo con `fundaia dns connect cloudflare --token-stdin < token.txt`",
        )
        .into());
    }
    if token.len() as u64 > LONGEST_TOKEN || token.contains(char::is_whitespace) {
        return Err(Refused::invalid(
            "eso no parece un token de API de Cloudflare. Pasa solo el token, en una línea",
        )
        .into());
    }
    Ok(token.to_owned())
}

fn connected_lines(connection: &DnsConnection) -> Vec<String> {
    let mut lines = vec![format!(
        "  {} {} conectado con la cuenta \"{}\" ({})",
        theme::CHECK.style(theme::success()),
        provider_name(&connection.provider),
        sanitise::plain(&connection.account_name).style(theme::strong()),
        method_name(&connection.method),
    )];
    lines.push(format!(
        "    {} {}",
        "Zonas:".style(theme::muted()),
        zones_summary(&connection.zones)
    ));
    lines.push(format!(
        "    {} {}",
        "Id:".style(theme::muted()),
        sanitise::plain(&connection.id).style(theme::muted())
    ));
    lines
}

async fn connect_in_browser(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.dns_providers().await?;
    let oauth = answer
        .body
        .cloudflare
        .as_ref()
        .is_some_and(|cloudflare| cloudflare.oauth);
    let template = answer
        .body
        .cloudflare
        .as_ref()
        .and_then(|cloudflare| cloudflare.token_template_url.clone());
    let page = connections_page(client.base());
    let opened = open::that_detached(&page).is_ok();

    if format.answered_in_json(&serde_json::json!({
        "url": page,
        "opened": opened,
        "oauth": oauth,
        "tokenTemplateUrl": template,
    })) {
        return Ok(());
    }

    for line in browser_lines(&page, opened, oauth, template.as_deref()) {
        println!("{line}");
    }
    Ok(())
}

fn connections_page(base: &str) -> String {
    format!("{}{CONNECTIONS_PAGE}", base.trim_end_matches('/'))
}

fn browser_lines(page: &str, opened: bool, oauth: bool, template: Option<&str>) -> Vec<String> {
    let mut lines = vec![
        format!("  {}", page.style(theme::accent())),
        format!(
            "  {}",
            if opened {
                "Abriendo el navegador…"
            } else {
                "Abre esa página en el navegador."
            }
            .style(theme::muted())
        ),
        String::new(),
    ];

    if oauth {
        lines.push(
            "  Allí pulsa Conectar con Cloudflare, elige la cuenta que tiene tu dominio y autoriza a Fundaia a leer sus zonas y editar sus registros DNS."
                .to_owned(),
        );
        lines.push(
            "  Al volver, la conexión aparece en la lista y sirve para todos tus dominios de esa cuenta."
                .to_owned(),
        );
    } else {
        lines.push(
            "  Esta instancia no tiene OAuth con Cloudflare, así que allí pulsa Pegar un token, créalo con la plantilla y pégalo."
                .to_owned(),
        );
        if let Some(template) = template {
            lines.push(format!(
                "    {} {}",
                "La plantilla del token está en".style(theme::muted()),
                sanitise::plain(template).style(theme::accent())
            ));
        }
    }

    lines.push(String::new());
    lines.push(format!(
        "  {}",
        "Sin navegador, usa `fundaia dns connect cloudflare --token-stdin < token.txt`. Después, `fundaia dns connections` la enseña."
            .style(theme::muted())
    ));
    lines
}

pub async fn disconnect(client: &ApiClient, connection_id: &str, format: Format) -> Result<()> {
    client.disconnect_dns(connection_id).await?;

    if format.answered_in_json(&serde_json::json!({ "disconnected": connection_id })) {
        return Ok(());
    }

    println!(
        "  {} Conexión {} desconectada.",
        theme::CHECK.style(theme::success()),
        sanitise::plain(connection_id).style(theme::strong())
    );
    println!(
        "  {}",
        "Los registros que ya creó se quedan en tu zona. Al quitar un dominio, Fundaia avisa de los que ya no pueda borrar."
            .style(theme::muted())
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cname() -> DnsRecordLine {
        DnsRecordLine {
            host: "empieza.alhertech.com".to_owned(),
            kind: "CNAME".to_owned(),
            content: "cname.fundaia.com".to_owned(),
        }
    }

    fn detection(json: serde_json::Value) -> DnsDetection {
        serde_json::from_value(json).expect("a detection")
    }

    fn connection() -> DnsConnection {
        serde_json::from_value(serde_json::json!({
            "id": "dnc_1",
            "provider": "cloudflare",
            "method": "token",
            "accountName": "Cuenta de ejemplo",
            "zones": ["example.test"],
            "createdAt": "2026-11-16T10:00:00.000Z",
            "lastUsedAt": null,
        }))
        .expect("a connection")
    }

    fn joined(lines: Vec<String>) -> String {
        lines.join("\n")
    }

    #[test]
    fn it_should_describe_a_record_as_host_type_and_target() {
        assert_eq!(
            described(&cname()),
            "empieza.alhertech.com (CNAME) → cname.fundaia.com"
        );
    }

    #[test]
    fn it_should_strip_escapes_the_server_could_send() {
        let record = DnsRecordLine {
            host: "evil\u{1b}[2J.example.com".to_owned(),
            ..cname()
        };
        assert!(!described(&record).contains('\u{1b}'));
    }

    #[test]
    fn it_should_read_an_answer_without_dns_as_nothing_to_clean() {
        let deletion: crate::api::models::Deletion =
            serde_json::from_str(r#"{"deleted":"prj_1"}"#).expect("a deletion without dns");
        assert!(deletion.dns.removed.is_empty() && deletion.dns.left.is_empty());
    }

    #[test]
    fn it_should_read_the_records_left_behind() {
        let deletion: crate::api::models::Deletion = serde_json::from_str(
            r#"{"deleted":"prj_1","dns":{"removed":[],"left":[{"host":"empieza.alhertech.com","type":"CNAME","content":"cname.fundaia.com"}]}}"#,
        )
        .expect("a deletion with dns");
        assert_eq!(deletion.dns.left[0].host, "empieza.alhertech.com");
    }

    #[test]
    fn it_should_read_the_providers_the_contract_describes() {
        let providers: DnsProviders = serde_json::from_str(
            r#"{"cloudflare":{"oauth":false,"tokenTemplateUrl":"https://dash.example.test/tokens"}}"#,
        )
        .expect("the providers");
        assert_eq!(
            providers
                .cloudflare
                .and_then(|cloudflare| cloudflare.token_template_url)
                .as_deref(),
            Some("https://dash.example.test/tokens")
        );
    }

    #[test]
    fn it_should_say_only_a_token_works_when_the_instance_has_no_oauth() {
        let providers: DnsProviders =
            serde_json::from_str(r#"{"cloudflare":{"oauth":false}}"#).expect("the providers");
        assert!(theme::silenced(|| joined(provider_lines(&providers)))
            .contains("solo con un token de API"));
    }

    #[test]
    fn it_should_offer_to_create_the_records_when_a_connection_reaches_the_zone() {
        let found = detection(serde_json::json!({
            "host": "app.example.test",
            "provider": "cloudflare",
            "zone": "example.test",
            "connection": { "id": "dnc_1", "accountName": "Cuenta de ejemplo" },
            "existing": [],
        }));
        assert!(theme::silenced(|| joined(detection_lines(&found)))
            .contains("`fundaia domains add <proyecto> <servicio> app.example.test --auto`"));
    }

    #[test]
    fn it_should_send_to_connect_when_no_connection_reaches_the_zone() {
        let found = detection(serde_json::json!({
            "host": "app.example.test",
            "provider": "cloudflare",
            "zone": null,
            "connection": null,
            "existing": [],
        }));
        assert!(theme::silenced(|| joined(detection_lines(&found)))
            .contains("`fundaia dns connect cloudflare`"));
    }

    #[test]
    fn it_should_show_what_the_name_serves_today() {
        let found = detection(serde_json::json!({
            "host": "app.example.test",
            "provider": "cloudflare",
            "zone": "example.test",
            "connection": { "id": "dnc_1", "accountName": "Cuenta de ejemplo" },
            "existing": [{ "type": "A", "content": "203.0.113.7" }],
        }));
        assert!(theme::silenced(|| joined(detection_lines(&found))).contains("203.0.113.7"));
    }

    #[test]
    fn it_should_say_records_are_made_by_hand_off_cloudflare() {
        let found = detection(serde_json::json!({
            "host": "app.example.test",
            "provider": null,
            "zone": null,
            "connection": null,
            "existing": [],
        }));
        assert!(theme::silenced(|| joined(detection_lines(&found)))
            .contains("crea tú el CNAME y el TXT"));
    }

    #[test]
    fn it_should_list_a_few_zones_and_count_the_rest() {
        let zones: Vec<String> = ["a.test", "b.test", "c.test", "d.test", "e.test"]
            .map(str::to_owned)
            .to_vec();
        assert_eq!(zones_summary(&zones), "a.test, b.test, c.test y 2 más");
    }

    #[test]
    fn it_should_open_the_connections_page_of_the_instance() {
        assert_eq!(
            connections_page("https://fundaia.example.test/"),
            "https://fundaia.example.test/conexiones"
        );
    }

    #[test]
    fn it_should_explain_pasting_a_token_when_the_instance_has_no_oauth() {
        assert!(theme::silenced(|| joined(browser_lines(
            "https://fundaia.example.test/conexiones",
            true,
            false,
            None
        )))
        .contains("pulsa Pegar un token"));
    }

    #[test]
    fn it_should_explain_authorising_in_cloudflare_when_the_instance_has_oauth() {
        assert!(theme::silenced(|| joined(browser_lines(
            "https://fundaia.example.test/conexiones",
            true,
            true,
            None
        )))
        .contains("pulsa Conectar con Cloudflare"));
    }

    #[test]
    fn it_should_read_the_token_without_the_line_break() {
        assert_eq!(
            token_from("cf-token-example\n").ok().as_deref(),
            Some("cf-token-example")
        );
    }

    #[test]
    fn it_should_refuse_an_empty_token_as_arguments_to_change() {
        let refused = token_from("  \n").expect_err("an empty token");
        assert_eq!(crate::exit::classify(&refused).code(), 4);
    }

    #[test]
    fn it_should_not_repeat_what_was_piped_when_it_is_not_a_token() {
        let refused = token_from("cf-secret-part another-part").expect_err("two words");
        assert!(!refused.to_string().contains("cf-secret-part"));
    }

    #[test]
    fn it_should_refuse_a_token_longer_than_any_cloudflare_issues() {
        let piped = "x".repeat(LONGEST_TOKEN as usize + 1);
        assert!(token_from(&piped).is_err());
    }

    #[test]
    fn it_should_show_the_account_it_connected() {
        assert!(theme::silenced(|| joined(connected_lines(&connection())))
            .contains("\"Cuenta de ejemplo\""));
    }
}
