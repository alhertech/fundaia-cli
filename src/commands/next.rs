use serde_json::Value;

use crate::api::models::NextStep;
use crate::usage::quoted;

const COMMAND_OF: &[(&str, &str, &[&str])] = &[
    ("deploy_service", "deploy", &["project", "service"]),
    ("read_logs", "logs", &["project", "service"]),
    ("read_metrics", "metrics", &["project", "service"]),
    ("audit_variables", "variables audit", &["project"]),
    ("read_incidents", "incidents", &["project", "service"]),
    ("list_deployment_approvals", "approvals", &["project"]),
    ("list_domains", "domains list", &["project", "service"]),
    ("list_workflow_runs", "workflows runs", &["project"]),
    ("read_cost_forecast", "costs", &["project"]),
];

pub fn command_for(next: &NextStep, environment: Option<&str>) -> Option<String> {
    let (_, command, names) = COMMAND_OF.iter().find(|(tool, _, _)| *tool == next.tool)?;
    let mut line = vec!["fundaia".to_owned(), (*command).to_owned()];
    for name in *names {
        line.push(quoted(next.arguments.get(*name)?.as_str()?));
    }
    let number = next.arguments.get("number").and_then(Value::as_u64);
    if let Some(number) = number.filter(|_| next.tool == "read_logs") {
        line.push(format!("--deployment {number}"));
    }
    if let Some(environment) = environment {
        line.push(format!("--env {}", quoted(environment)));
    }
    Some(line.join(" "))
}

pub fn with_commands(mut answer: Value, environment: Option<&str>) -> Value {
    annotate(&mut answer, environment);
    answer
}

fn annotate(value: &mut Value, environment: Option<&str>) {
    match value {
        Value::Array(items) => items
            .iter_mut()
            .for_each(|item| annotate(item, environment)),
        Value::Object(fields) => {
            if let Some(next) = fields.get_mut("next").filter(|next| next.is_object()) {
                let command = serde_json::from_value(next.clone())
                    .ok()
                    .and_then(|step| command_for(&step, environment));
                if let Some(command) = command {
                    next["command"] = command.into();
                }
            }
            fields
                .values_mut()
                .for_each(|below| annotate(below, environment));
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(tool: &str) -> NextStep {
        let arguments = serde_json::json!({ "project": "tienda", "service": "api", "number": 4 });
        serde_json::from_value(serde_json::json!({ "tool": tool, "arguments": arguments }))
            .expect("a step reads back")
    }

    #[test]
    fn it_should_name_the_command_that_reads_the_log_of_that_deployment() {
        assert_eq!(
            command_for(&step("read_logs"), None).as_deref(),
            Some("fundaia logs tienda api --deployment 4")
        );
    }

    #[test]
    fn it_should_keep_the_environment_the_answer_came_from() {
        assert_eq!(
            command_for(&step("audit_variables"), Some("staging")).as_deref(),
            Some("fundaia variables audit tienda --env staging")
        );
    }

    #[test]
    fn it_should_name_no_command_for_a_tool_it_does_not_know() {
        assert_eq!(command_for(&step("invented_later"), None), None);
    }

    #[test]
    fn it_should_only_name_commands_the_parser_accepts() {
        let unreadable: Vec<&str> = COMMAND_OF
            .iter()
            .filter(|(_, command, names)| {
                let line = ["fundaia"]
                    .into_iter()
                    .chain(command.split(' '))
                    .chain(names.iter().copied())
                    .map(Into::into)
                    .collect();
                crate::usage::parse(line).is_err()
            })
            .map(|(tool, _, _)| *tool)
            .collect();
        assert_eq!(unreadable, Vec::<&str>::new());
    }

    #[test]
    fn it_should_add_the_command_beside_the_tool() {
        let answer = serde_json::json!({ "findings": [{ "next": {
            "tool": "read_metrics",
            "arguments": { "project": "tienda", "service": "api" }
        } }] });
        assert_eq!(
            with_commands(answer, None)["findings"][0]["next"]["command"],
            "fundaia metrics tienda api"
        );
    }
}
