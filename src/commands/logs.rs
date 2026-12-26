use anyhow::Result;
use clap::Args;
use owo_colors::OwoColorize;

use crate::api::client::{ApiClient, LogFilter};
use crate::api::models::LogLine;
use crate::exit::Refused;
use crate::output;
use crate::output::Format;
use crate::render::logs::{render_line, LineFormat};
use crate::render::theme;

#[derive(Args)]
pub struct LogsArgs {
    pub project: String,
    pub service: String,

    /// Follow the live output.
    #[arg(long, short)]
    pub follow: bool,

    /// How many of the last lines, 200 by default and 100 with --json.
    #[arg(long, short = 'n')]
    pub tail: Option<usize>,

    /// Only one stream (build, deploy, runtime or system).
    #[arg(long)]
    pub stream: Option<String>,

    /// Only one step of the deployment (queue, checkout, build, start, health
    /// or live), the same six the pipeline draws.
    #[arg(long)]
    pub step: Option<String>,

    /// Which deployment, by the number `history` shows. The newest by default.
    #[arg(long)]
    pub deployment: Option<u32>,

    /// Prefix each line with the time the platform recorded it.
    #[arg(long, short = 't')]
    pub timestamps: bool,

    /// Only one request, by its trace id. The lines print theirs in the
    /// gutter, so this is what you paste after reading one.
    #[arg(long)]
    pub trace: Option<String>,
}

const TAIL_FOR_A_PERSON: usize = 200;
const TAIL_FOR_A_PROGRAM: usize = 100;
const MOST_DEPLOYMENTS: usize = 100;

pub async fn run(client: &ApiClient, args: &LogsArgs, output_format: Format) -> Result<()> {
    let format = LineFormat::with_stream()
        .showing_time(args.timestamps)
        .showing_traces(args.trace.as_deref().is_none());
    let trace = args.trace.as_deref().map(str::to_lowercase);
    let tail = args.tail.unwrap_or(if output_format.is_json() {
        TAIL_FOR_A_PROGRAM
    } else {
        TAIL_FOR_A_PERSON
    });

    let (_, service) = client.locate(&args.project, &args.service).await?;
    let enough = args.deployment.map_or(1, |_| MOST_DEPLOYMENTS);
    let deployments = client.newest_deployments(&service.id, enough).await?;

    let chosen = match args.deployment {
        Some(wanted) => deployments.iter().find(|one| one.number == wanted),
        None => deployments.first(),
    };

    let Some(deployment) = chosen else {
        if let Some(wanted) = args.deployment {
            return Err(Refused::not_found(format!(
                "`{}` no tiene ningún despliegue #{wanted}",
                service.name
            ))
            .into());
        }
        if !output_format.is_json() {
            println!("`{}` no se ha desplegado todavía.", service.name);
        }
        return Ok(());
    };

    let matches = |candidate: &str| {
        args.stream
            .as_deref()
            .is_none_or(|wanted| candidate == wanted)
    };

    if !args.follow {
        let lines = client
            .read_log(
                &deployment.id,
                0,
                LogFilter {
                    stage: args.step.as_deref(),
                    trace: trace.as_deref(),
                    stream: args.stream.as_deref(),
                    tail: Some(tail),
                },
            )
            .await?;
        let start = lines.len().saturating_sub(tail);

        let mut out = output::Lines::lock();
        for line in lines
            .iter()
            .skip(start)
            .filter(|line| matches(&line.stream))
        {
            if output_format.is_json() {
                out.line(output_format.written(line));
            } else {
                out.line(render_line(line, format));
            }
        }
        out.finish();
        if output_format.is_json() && args.tail.is_none() && lines.len() >= tail {
            output_format.notice(
                tail,
                "hay más líneas antes de estas",
                &format!("--tail {}", tail * 5),
            );
        }
        return Ok(());
    }

    if !output_format.is_json() {
        println!(
            "  {} {} #{}{} (Ctrl-C para salir)",
            theme::ARROW.style(theme::accent()),
            service.name.style(theme::strong()),
            deployment.number,
            args.step
                .as_deref()
                .map_or_else(String::new, |step| format!(", {step}")),
        );
    }

    let in_trace = |line: &LogLine| {
        trace
            .as_deref()
            .is_none_or(|wanted| line.trace_id.as_deref() == Some(wanted))
    };

    let show = |line: &LogLine| {
        if output_format.is_json() {
            output_format.emit(line);
        } else {
            println!("{}", render_line(line, format));
        }
    };

    let recent = client
        .read_log(
            &deployment.id,
            0,
            LogFilter {
                stage: args.step.as_deref(),
                trace: trace.as_deref(),
                stream: args.stream.as_deref(),
                tail: Some(tail.max(1)),
            },
        )
        .await?;
    for line in recent.iter().skip(recent.len().saturating_sub(tail)) {
        show(line);
    }

    client
        .stream_log(
            &deployment.id,
            resumed_after(&recent),
            args.step.as_deref(),
            |line| {
                if matches(&line.stream) && in_trace(&line) {
                    show(&line);
                }
            },
        )
        .await
}

fn resumed_after(shown: &[LogLine]) -> u64 {
    shown.last().map_or(0, |line| line.sequence)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::cli::Cli;

    fn numbered(sequence: u64) -> LogLine {
        LogLine {
            sequence,
            at: None,
            stream: "runtime".into(),
            level: "info".into(),
            message: "listening".into(),
            stage: None,
            trace_id: None,
        }
    }

    #[test]
    fn it_should_follow_on_from_the_last_line_already_shown() {
        assert_eq!(
            resumed_after(&[numbered(40), numbered(41), numbered(42)]),
            42
        );
    }

    #[test]
    fn it_should_follow_from_the_start_when_nothing_was_shown() {
        assert_eq!(resumed_after(&[]), 0);
    }

    #[test]
    fn it_should_still_read_logs_with_a_project_and_a_service() {
        assert!(Cli::try_parse_from(["fundaia", "logs", "tienda", "api", "-n", "50"]).is_ok());
    }
}
