use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::api::models::Deployment;
use crate::output::Format;
use crate::render::table::{short_sha, truncate, Cell, Table};
use crate::render::time::elapsed;
use crate::render::{diff, sanitise, theme, time};

#[derive(Args)]
pub struct CommitArgs {
    pub project: String,
    pub service: String,

    /// The commit hash, abbreviated or whole.
    pub commit: Option<String>,

    /// One file, by the path the list reports.
    #[arg(long)]
    pub file: Option<String>,

    /// The list of files and nothing else.
    #[arg(long)]
    pub stat: bool,
}

pub fn what_shipped(deployment: &Deployment) -> String {
    sanitise::plain(
        deployment
            .commit_subject
            .as_deref()
            .unwrap_or(&deployment.trigger),
    )
}

const MOST_DEPLOYMENTS: usize = 100;

pub const SERVICES_AT_ONCE: usize = 6;

pub async fn history(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    limit: usize,
    commit: Option<&str>,
    format: Format,
) -> Result<()> {
    let (_, found) = client.locate(project_reference, service_reference).await?;
    let deployments = match commit {
        Some(sha) => client.deployments_of_commit(&found.id, sha).await?,
        None => {
            let one_more = limit.saturating_add(1).clamp(1, MOST_DEPLOYMENTS);
            client.newest_deployments(&found.id, one_more).await?
        }
    };
    if deployments.len() > limit {
        format.notice(
            limit,
            "hay despliegues más antiguos",
            &format!("--limit {}", (limit * 2).clamp(1, MOST_DEPLOYMENTS)),
        );
    }

    if format.is_json() {
        let limited: Vec<_> = deployments.iter().take(limit).collect();
        format.emit(&limited);
        return Ok(());
    }

    let mut table = Table::new(&["#", "estado", "motivo", "commit", "duración", "asunto"]);

    for deployment in deployments.iter().take(limit) {
        let duration = elapsed(&deployment.created_at, deployment.finished_at.as_deref());

        table.push(vec![
            Cell::plain(format!("{}", deployment.number)),
            Cell::styled(
                deployment.status.clone(),
                theme::deployment_status_style(&deployment.status),
            ),
            Cell::styled(
                if deployment.no_cache {
                    format!("{}, sin caché", deployment.trigger)
                } else {
                    deployment.trigger.clone()
                },
                theme::muted(),
            ),
            Cell::styled(
                deployment
                    .commit_sha
                    .as_ref()
                    .map(|sha| short_sha(sha).to_owned())
                    .unwrap_or_default(),
                theme::muted(),
            ),
            Cell::plain(duration),
            Cell::plain(truncate(
                deployment
                    .failure_message
                    .as_ref()
                    .or(deployment.commit_subject.as_ref())
                    .map(String::as_str)
                    .unwrap_or(""),
                52,
            )),
        ]);
    }

    table.print_or(format_args!("`{}` no se ha desplegado nunca.", found.name));
    Ok(())
}

pub async fn commit(client: &ApiClient, args: CommitArgs, format: Format) -> Result<()> {
    let (_, found) = client.locate(&args.project, &args.service).await?;

    let sha = match args.commit {
        Some(given) => given,
        None => {
            let deployments = client.deployments(&found.id).await?;
            let Some(shipped) = deployments.iter().find_map(|one| one.commit_sha.clone()) else {
                println!("`{}` no ha desplegado nunca un commit.", found.name);
                return Ok(());
            };
            shipped
        }
    };

    let answer = client.commit_change(&found.id, &sha).await?;

    if format.answered_in_json(&answer) {
        return Ok(());
    }

    if let Some(unavailable) = &answer.unavailable {
        println!("{}", unavailable.message);
        return Ok(());
    }

    let Some(change) = &answer.commit else {
        println!("GitHub no ha dicho nada de ese commit.");
        return Ok(());
    };

    print_commit_heading(change);

    if let Some(path) = &args.file {
        let Some(only) = change.files.iter().find(|one| &one.path == path) else {
            println!("`{path}` no está entre los ficheros de este commit.");
            return Ok(());
        };
        diff::print_file(only);
        return Ok(());
    }

    let mut table = Table::new(&["estado", "", "+", "−", "fichero"]);
    for one in &change.files {
        table.push(vec![
            Cell::plain(diff::status_word(&one.status).to_owned()),
            Cell::plain(diff::proportion(one.additions, one.deletions)),
            Cell::styled(format!("{}", one.additions), theme::success()),
            Cell::styled(format!("{}", one.deletions), theme::danger()),
            Cell::plain(truncate(&one.path, 64)),
        ]);
    }
    table.print();

    if change.truncated {
        println!(
            "{}",
            "GitHub solo lista los 300 primeros ficheros de un commit; hay más."
                .style(theme::warning())
        );
    }

    if !args.stat {
        for one in &change.files {
            diff::print_file(one);
        }
    }

    Ok(())
}

fn print_commit_heading(change: &crate::api::models::CommitChange) {
    let author = change
        .author
        .as_ref()
        .map(|account| account.login.clone())
        .or_else(|| change.author_name.clone())
        .unwrap_or_else(|| "autor desconocido".to_owned());

    println!(
        "{} {}",
        short_sha(&change.sha).style(theme::accent()),
        change.subject.clone().style(theme::strong())
    );
    println!(
        "{}",
        format!(
            "{author}, {}, {} ficheros, +{} −{}",
            change.repo_full_name,
            change.files.len(),
            change.additions,
            change.deletions
        )
        .style(theme::muted())
    );
    if let Some(url) = &change.html_url {
        println!("{}", url.clone().style(theme::muted()));
    }
    println!();
}

pub async fn activity(
    client: &ApiClient,
    project_reference: &str,
    limit: usize,
    format: Format,
) -> Result<()> {
    let project = client.find_project(project_reference).await?;
    let entries = client.activity(&project.id, limit).await?;

    if format.answered_in_json(&entries) {
        return Ok(());
    }

    if entries.is_empty() {
        println!("Todavía no se ha hecho nada en `{}`.", project.name);
        return Ok(());
    }

    println!();
    let mut table = Table::new(&["cuándo", "quién", "qué"]);

    for entry in &entries {
        table.push(vec![
            Cell::styled(time::when(&entry.at), theme::muted()),
            Cell::styled(
                entry
                    .actor
                    .display_name
                    .clone()
                    .unwrap_or_else(|| entry.actor.id.clone()),
                theme::strong(),
            ),
            Cell::plain(entry.summary.clone()),
        ]);
    }

    table.print();
    println!();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_strip_the_escapes_out_of_the_subject_a_deployment_shipped() {
        let shipped = Deployment {
            id: "dep_4".to_owned(),
            number: 4,
            status: "active".to_owned(),
            trigger: "git-push".to_owned(),
            commit_sha: None,
            commit_subject: Some("fix: health \u{1b}[2J\u{1b}]0;title\u{7}check".to_owned()),
            failure_message: None,
            created_at: "2026-09-20T10:00:00.000Z".to_owned(),
            finished_at: None,
            no_cache: false,
        };

        assert_eq!(what_shipped(&shipped), "fix: health check");
    }
}
