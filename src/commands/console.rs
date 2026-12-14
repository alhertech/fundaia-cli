use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::ApiClient;
use crate::output::Format;
use crate::render::number;
use crate::render::sanitise;
use crate::render::theme;

pub async fn exec(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    command: &[String],
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let answer = client
        .run_in_service(&service.id, &command.join(" "))
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let run = &answer.body.run;
    if !run.stdout.is_empty() {
        print!("{}", sanitise::with_colour(&run.stdout));
        if !run.stdout.ends_with('\n') {
            println!();
        }
    }
    if !run.stderr.is_empty() {
        eprint!("{}", sanitise::with_colour(&run.stderr));
        if !run.stderr.ends_with('\n') {
            eprintln!();
        }
    }

    let ended = if run.timed_out {
        "tiempo agotado (60 s)".to_owned()
    } else {
        format!("exit {}", run.exit_code)
    };
    let seconds = run.duration_millis as f64 / 1000.0;
    if run.exit_code == 0 && !run.timed_out {
        eprintln!(
            "  {}",
            format!("{ended} ({} s)", number::decimal(seconds, 1)).style(theme::muted())
        );
    } else {
        eprintln!(
            "  {} {}",
            theme::CROSS.style(theme::danger()),
            format!("{ended} ({} s)", number::decimal(seconds, 1)).style(theme::danger())
        );
    }
    if run.truncated {
        eprintln!(
            "  {}",
            "Salida recortada a 64 KB por flujo.".style(theme::warning())
        );
    }
    Ok(())
}

pub async fn pull(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let answer = client.pull_image(&service.id).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let check = &answer.body.check;
    let image = sanitise::plain(&check.image);
    match check.outcome.as_str() {
        "updating" => println!(
            "  {} Hay una imagen nueva de {} y se está desplegando. `fundaia watch` la sigue.",
            theme::CHECK.style(theme::success()),
            image.style(theme::strong())
        ),
        "held" => println!(
            "  {} Hay una imagen nueva de {}, pero el entorno está congelado, así que se desplegará al terminar.",
            theme::PENDING.style(theme::warning()),
            image.style(theme::strong())
        ),
        "deploying" => println!(
            "  {} Ya hay un despliegue en marcha; baja {} por su cuenta.",
            theme::PENDING.style(theme::muted()),
            image.style(theme::strong())
        ),
        _ => println!(
            "  {} {} ya es la última imagen de su etiqueta.",
            theme::CHECK.style(theme::success()),
            image.style(theme::strong())
        ),
    }
    Ok(())
}
