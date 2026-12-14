use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::{ApiClient, DeployLinkRequest};
use crate::api::models::{CatalogueEntry, CatalogueService, CatalogueVariable, DeployLinkPlan};
use crate::output::Format;
use crate::render::number;
use crate::render::sanitise;
use crate::render::theme;

pub async fn show_template(client: &ApiClient, key: &str, format: Format) -> Result<()> {
    let answer = client.catalogue_entry(key).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print_entry(&answer.body.template, client.base());
    Ok(())
}

pub async fn deploy_link(
    client: &ApiClient,
    request: DeployLinkRequest<'_>,
    html: bool,
    format: Format,
) -> Result<()> {
    let answer = client.deploy_link(&request).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!(
        "{}",
        snippet_of(&answer.body, html || request.theme == "auto")
    );
    Ok(())
}

pub fn snippet_of(plan: &DeployLinkPlan, html: bool) -> String {
    if html {
        plan.html.clone()
    } else {
        plan.markdown.clone()
    }
}

pub fn memory_words(memory_mb: u32) -> String {
    if memory_mb < 1024 {
        return format!("{memory_mb} MB");
    }
    let gigabytes = f64::from(memory_mb) / 1024.0;
    if gigabytes.fract() == 0.0 {
        format!("{gigabytes:.0} GB")
    } else {
        format!("{} GB", number::decimal(gigabytes, 1))
    }
}

pub fn euros_words(micros: u64) -> String {
    let euros = micros as f64 / 1_000_000.0;
    if euros < 10.0 {
        format!("{} €", number::decimal(euros, 2))
    } else {
        format!("{euros:.0} €")
    }
}

pub fn origin_words(variable: &CatalogueVariable) -> String {
    match variable.origin.as_str() {
        "generated" => "se genera al crearla".to_owned(),
        "reference" => format!(
            "referencia a {}",
            sanitise::plain(&variable.providers.join(" y "))
        ),
        "platform" => "el dominio público".to_owned(),
        _ => "valor de la plantilla".to_owned(),
    }
}

fn site_of(base: &str) -> &str {
    base.trim_end_matches('/')
}

fn print_entry(entry: &CatalogueEntry, base: &str) {
    println!();
    println!(
        "  {}  {}  {}",
        sanitise::plain(&entry.display_name).style(theme::strong()),
        entry.key.style(theme::accent()),
        sanitise::plain(&entry.category_label).style(theme::muted()),
    );
    if !entry.summary.is_empty() {
        println!(
            "      {}",
            sanitise::plain(&entry.summary).style(theme::muted())
        );
    }
    let estimate = entry
        .estimate
        .as_ref()
        .map(|estimate| {
            format!(
                ", hasta {} al mes de memoria",
                euros_words(estimate.memory_micros)
            )
        })
        .unwrap_or_default();
    println!(
        "      {}",
        format!("{} de memoria{estimate}", memory_words(entry.memory_mb)).style(theme::muted())
    );

    println!();
    println!("  {}", "Qué crea".style(theme::strong()));
    for service in &entry.services {
        print_service(service);
    }

    if !entry.sign_in.is_empty() {
        println!();
        println!("  {}", "Al entrar".style(theme::strong()));
        println!("      {}", sanitise::plain(&entry.sign_in));
    }

    println!();
    println!(
        "  {} {}/plantillas/{}",
        "Página".style(theme::muted()),
        site_of(base),
        entry.key
    );
    println!(
        "  {} {}{}",
        "Desplegar".style(theme::muted()),
        site_of(base),
        sanitise::plain(&entry.deploy_path)
    );
    println!(
        "  {} {}",
        "README".style(theme::muted()),
        format!("fundaia deploy-link --stack {}", entry.key).style(theme::muted())
    );
    println!();
}

fn print_service(service: &CatalogueService) {
    let reach = if service.public {
        "público"
    } else {
        "red privada"
    };
    let port = service
        .container_port
        .map(|port| format!(", puerto {port}"))
        .unwrap_or_default();
    println!(
        "    {} {}  {}",
        theme::ARROW.style(theme::muted()),
        sanitise::plain(&service.name).style(theme::strong()),
        sanitise::plain(&service.image).style(theme::accent()),
    );
    println!(
        "        {}",
        format!("{}, {reach}{port}", memory_words(service.memory_mb)).style(theme::muted())
    );
    for volume in &service.volumes {
        println!(
            "        {} {}",
            "volumen".style(theme::muted()),
            sanitise::plain(volume)
        );
    }
    for variable in &service.variables {
        println!(
            "        {}  {}",
            sanitise::plain(&variable.key),
            origin_words(variable).style(theme::muted())
        );
    }
    if !service.offers.is_empty() {
        println!(
            "        {}",
            format!(
                "ofrece {} a los servicios que conectes",
                sanitise::plain(&service.offers.join(", "))
            )
            .style(theme::muted())
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> DeployLinkPlan {
        DeployLinkPlan {
            title: "Ghost".to_owned(),
            url: "https://infrastructure.fundaia.com/desplegar?plantilla=ghost".to_owned(),
            button_url: String::new(),
            markdown: "[![Desplegar en Fundaia](b)](u)".to_owned(),
            html: "<a href=\"u\"><img src=\"b\"></a>".to_owned(),
        }
    }

    fn variable(origin: &str, providers: &[&str]) -> CatalogueVariable {
        CatalogueVariable {
            key: "DB".to_owned(),
            origin: origin.to_owned(),
            secret: false,
            providers: providers.iter().map(|one| (*one).to_owned()).collect(),
        }
    }

    #[test]
    fn it_should_print_the_markdown_snippet_by_default() {
        assert_eq!(
            snippet_of(&plan(), false),
            "[![Desplegar en Fundaia](b)](u)"
        );
    }

    #[test]
    fn it_should_print_the_html_snippet_when_asked() {
        assert_eq!(
            snippet_of(&plan(), true),
            "<a href=\"u\"><img src=\"b\"></a>"
        );
    }

    #[test]
    fn it_should_word_memory_under_a_gigabyte_in_megabytes() {
        assert_eq!(memory_words(512), "512 MB");
    }

    #[test]
    fn it_should_word_a_gigabyte_and_a_half_with_a_comma() {
        assert_eq!(memory_words(1536), "1,5 GB");
    }

    #[test]
    fn it_should_word_a_round_number_of_gigabytes_without_decimals() {
        assert_eq!(memory_words(2048), "2 GB");
    }

    #[test]
    fn it_should_word_a_small_amount_of_euros_with_cents() {
        assert_eq!(euros_words(7_500_000), "7,50 €");
    }

    #[test]
    fn it_should_word_a_large_amount_of_euros_without_cents() {
        assert_eq!(euros_words(15_000_000), "15 €");
    }

    #[test]
    fn it_should_word_a_reference_with_its_providers() {
        assert_eq!(
            origin_words(&variable("reference", &["MySQL"])),
            "referencia a MySQL"
        );
    }

    #[test]
    fn it_should_word_a_generated_secret_without_its_value() {
        assert_eq!(
            origin_words(&variable("generated", &[])),
            "se genera al crearla"
        );
    }

    #[test]
    fn it_should_word_an_origin_it_does_not_know_as_the_template_s() {
        assert_eq!(
            origin_words(&variable("algo-nuevo", &[])),
            "valor de la plantilla"
        );
    }
}
