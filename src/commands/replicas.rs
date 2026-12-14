use anyhow::Result;
use owo_colors::OwoColorize;
use serde_json::{json, Value};

use crate::api::client::ApiClient;
use crate::api::models::{Autoscale, AutoscaleDecision, ReplicaContainer, ReplicaSet};
use crate::output::Format;
use crate::render::sanitise;
use crate::render::table::{Cell, Table};
use crate::render::theme;

pub async fn list(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (project, service) = client.locate(project_reference, service_reference).await?;
    let answer = client.replicas(&service.id).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!("{}", summary(&answer.body));
    let mut table = Table::new(&["#", "servidor", "puerto", "estado", "contenedor"]);
    for replica in &answer.body.replicas {
        table.push(vec![
            Cell::styled(format!("{}", replica.ordinal + 1), theme::muted()),
            Cell::styled(sanitise::plain(&replica.server.name), theme::strong()),
            Cell::plain(format!("{}:{}", replica.host, replica.port)),
            Cell::styled(state_word(replica), theme::muted()),
            Cell::styled(sanitise::plain(&replica.container), theme::muted()),
        ]);
    }

    table.print_or(format_args!(
        "`{}` no está desplegado. fundaia deploy {} {}",
        service.name, project.slug, service.slug
    ));

    if let Some(autoscale) = &answer.body.autoscale {
        print_autoscale(autoscale);
    }
    Ok(())
}

fn print_autoscale(autoscale: &Autoscale) {
    let Some(policy) = &autoscale.policy else {
        return;
    };
    println!();
    println!(
        "  {} {}",
        "Autoescalado:".style(theme::strong()),
        sanitise::plain(&policy.description)
    );
    println!(
        "  {}",
        desired_line(autoscale.desired, autoscale.current).style(theme::muted())
    );
    if autoscale.waiting_for_approval {
        println!(
            "  {}",
            "El entorno está protegido, así que vuelve a guardarlo con --confirm para que actúe."
                .style(theme::warning())
        );
    }
    if autoscale.decisions.is_empty() {
        return;
    }
    let mut table = Table::new(&["cuándo", "réplicas", "resultado", "motivo"]);
    for decision in &autoscale.decisions {
        table.push(vec![
            Cell::styled(sanitise::plain(&decision.at), theme::muted()),
            Cell::plain(format!("{} → {}", decision.from, decision.to)),
            Cell::styled(outcome_word(decision), theme::muted()),
            Cell::plain(sanitise::plain(&decision.reason)),
        ]);
    }
    table.print();
}

fn desired_line(desired: u32, current: Option<u32>) -> String {
    match current {
        Some(current) if current == desired => format!("Quiere {desired} y tiene {current}"),
        Some(current) => format!("Quiere {desired}, ahora {current}, va de camino"),
        None => format!("Quiere {desired}; aún no hay nada desplegado"),
    }
}

fn outcome_word(decision: &AutoscaleDecision) -> &'static str {
    match decision.outcome.as_str() {
        "scaled" => "aplicado",
        "redeployed" => "con un despliegue nuevo",
        "held" => "retenido",
        _ => "no se pudo",
    }
}

pub fn autoscale_body(
    range: &str,
    target_cpu: Option<u32>,
    target_rpm: Option<u32>,
    cooldown: Option<u32>,
) -> Result<Value, String> {
    let trimmed = range.trim();
    if trimmed.eq_ignore_ascii_case("off") {
        if target_cpu.is_some() || target_rpm.is_some() || cooldown.is_some() {
            return Err(
                "--autoscale off no lleva objetivos, así que quita --target-cpu, --target-rpm y --cooldown"
                    .to_string(),
            );
        }
        return Ok(Value::Null);
    }

    let (min, max) = replica_range(trimmed)?;
    if target_cpu.is_none() && target_rpm.is_none() {
        return Err("di qué vigilar, con --target-cpu 70, --target-rpm 600 o los dos".to_string());
    }

    let mut body = json!({ "min": min, "max": max });
    if let Some(cpu) = target_cpu {
        body["targetCpuPercent"] = json!(cpu);
    }
    if let Some(rpm) = target_rpm {
        body["targetRequestsPerMinute"] = json!(rpm);
    }
    if let Some(seconds) = cooldown {
        body["cooldownSeconds"] = json!(seconds);
    }
    Ok(body)
}

fn replica_range(text: &str) -> Result<(u32, u32), String> {
    let refusal = || {
        format!(
            "`{text}` no es un rango de réplicas. Escribe, por ejemplo, 1-5, 2-4, o 3 para fijarlo"
        )
    };
    let (low, high) = match text.split_once('-') {
        Some((low, high)) => (low.trim(), high.trim()),
        None => (text, text),
    };
    let min = low.parse::<u32>().map_err(|_| refusal())?;
    let max = high.parse::<u32>().map_err(|_| refusal())?;
    if min == 0 || max > 10 {
        return Err("el autoescalado va de 1 a 10 réplicas".to_string());
    }
    if min > max {
        return Err("el mínimo de réplicas no puede pasar del máximo".to_string());
    }
    Ok((min, max))
}

fn summary(set: &ReplicaSet) -> String {
    let spread = if set.spread {
        ", repartidas entre servidores"
    } else {
        ""
    };
    format!(
        "{} de {} en marcha{}",
        set.running,
        set.requested.max(1),
        spread
    )
}

fn state_word(replica: &ReplicaContainer) -> &'static str {
    match replica.state.as_str() {
        "running" => "en marcha",
        "stopped" => "parado",
        "missing" => "no existe",
        _ => "sin respuesta del servidor",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::ReplicaServer;

    fn replica(state: &str) -> ReplicaContainer {
        ReplicaContainer {
            ordinal: 1,
            container: "infra-tienda-web-7-r1".to_string(),
            server: ReplicaServer {
                id: "local".to_string(),
                name: "principal".to_string(),
            },
            host: "127.0.0.1".to_string(),
            port: 34002,
            state: state.to_string(),
        }
    }

    #[test]
    fn says_how_many_run_of_how_many_were_asked() {
        let set = ReplicaSet {
            requested: 3,
            spread: false,
            running: 2,
            replicas: vec![],
            autoscale: None,
        };
        assert_eq!(summary(&set), "2 de 3 en marcha");
    }

    #[test]
    fn says_when_the_replicas_spread_over_servers() {
        let set = ReplicaSet {
            requested: 2,
            spread: true,
            running: 2,
            replicas: vec![],
            autoscale: None,
        };
        assert_eq!(
            summary(&set),
            "2 de 2 en marcha, repartidas entre servidores"
        );
    }

    #[test]
    fn names_a_replica_on_a_server_that_does_not_answer() {
        assert_eq!(
            state_word(&replica("unknown")),
            "sin respuesta del servidor"
        );
    }

    #[test]
    fn builds_a_policy_from_a_range_and_targets() {
        assert_eq!(
            autoscale_body("1-5", Some(70), Some(600), Some(300)),
            Ok(json!({
                "min": 1,
                "max": 5,
                "targetCpuPercent": 70,
                "targetRequestsPerMinute": 600,
                "cooldownSeconds": 300
            }))
        );
    }

    #[test]
    fn leaves_out_the_targets_not_given() {
        assert_eq!(
            autoscale_body("2-4", Some(70), None, None),
            Ok(json!({ "min": 2, "max": 4, "targetCpuPercent": 70 }))
        );
    }

    #[test]
    fn takes_a_single_count_as_a_fixed_range() {
        assert_eq!(
            autoscale_body("3", None, Some(100), None),
            Ok(json!({ "min": 3, "max": 3, "targetRequestsPerMinute": 100 }))
        );
    }

    #[test]
    fn turns_autoscaling_off() {
        assert_eq!(autoscale_body("off", None, None, None), Ok(Value::Null));
    }

    #[test]
    fn refuses_targets_when_turning_it_off() {
        assert!(autoscale_body("off", Some(70), None, None).is_err());
    }

    #[test]
    fn refuses_a_policy_without_a_target() {
        assert_eq!(
            autoscale_body("1-5", None, None, None),
            Err("di qué vigilar, con --target-cpu 70, --target-rpm 600 o los dos".to_string())
        );
    }

    #[test]
    fn refuses_a_minimum_above_the_maximum() {
        assert!(autoscale_body("5-2", Some(70), None, None).is_err());
    }

    #[test]
    fn refuses_more_than_ten_replicas() {
        assert!(autoscale_body("1-12", Some(70), None, None).is_err());
    }

    #[test]
    fn refuses_a_range_that_is_not_numbers() {
        assert!(autoscale_body("muchas", Some(70), None, None).is_err());
    }

    #[test]
    fn says_the_count_is_on_its_way() {
        assert_eq!(desired_line(4, Some(2)), "Quiere 4, ahora 2, va de camino");
    }
}
