use anyhow::Result;
use clap::{Args, Subcommand};
use owo_colors::OwoColorize;

use crate::api::client::{ApiClient, DeployLinkRequest};
use crate::api::models::{
    CatalogueEntry, CatalogueService, CatalogueVariable, DeployLinkPlan, Template, TemplatesPage,
};
use crate::output::Format;
use crate::render::{number, sanitise, theme};

#[derive(Subcommand)]
pub enum TemplatesCommand {
    /// Una plantilla con detalle, es decir, los servicios que crea con su imagen
    /// y versión, sus volúmenes, las variables que genera (nunca sus valores),
    /// la memoria, lo que costaría y su página pública.
    Show {
        /// Su clave, como wordpress, ghost, postgres-16… (las dan
        /// `fundaia templates` y `fundaia stack list`).
        key: String,
    },
}

#[derive(Args)]
pub struct DeployLinkArgs {
    /// Una pila o un componente del catálogo, como wordpress, ghost, postgres-16…
    #[arg(long, conflicts_with = "repo", required_unless_present = "repo")]
    pub stack: Option<String>,

    /// Un repositorio de GitHub, como propietario/nombre.
    #[arg(long)]
    pub repo: Option<String>,

    /// Con --repo, la rama que se despliega. La principal del repositorio si
    /// no se dice.
    #[arg(long, conflicts_with = "stack")]
    pub branch: Option<String>,

    /// Con --repo, la carpeta que se construye, para un monorepo (apps/web).
    #[arg(long, conflicts_with = "stack")]
    pub root: Option<String>,

    /// El nombre del proyecto que se crea. El de la plantilla o el del
    /// repositorio si no se dice.
    #[arg(long)]
    pub name: Option<String>,

    /// El tema del botón, oscuro (para páginas claras), claro, o auto, que sigue
    /// el tema de quien lee y solo existe en HTML.
    #[arg(long, default_value = "oscuro", value_parser = ["oscuro", "claro", "auto"])]
    pub theme: String,

    /// Imprime el fragmento HTML en vez del Markdown.
    #[arg(long)]
    pub html: bool,
}

async fn show_template(client: &ApiClient, key: &str, format: Format) -> Result<()> {
    let answer = client.catalogue_entry(key).await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    print_entry(&answer.body.template, client.base());
    Ok(())
}

pub async fn deploy_link(client: &ApiClient, args: &DeployLinkArgs, format: Format) -> Result<()> {
    let answer = client
        .deploy_link(&DeployLinkRequest {
            template: args.stack.as_deref(),
            repository: args.repo.as_deref(),
            branch: args.branch.as_deref(),
            root_directory: args.root.as_deref(),
            name: args.name.as_deref(),
            theme: &args.theme,
        })
        .await?;

    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    println!(
        "{}",
        snippet_of(&answer.body, args.html || args.theme == "auto")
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

pub async fn templates(
    client: &ApiClient,
    command: Option<TemplatesCommand>,
    format: Format,
) -> Result<()> {
    match command {
        None => list_templates(client, format).await,
        Some(TemplatesCommand::Show { key }) => show_template(client, &key, format).await,
    }
}

pub fn ids_of(options: &[crate::api::models::ClaudeOption], default: &str) -> String {
    options
        .iter()
        .map(|one| {
            if one.id == default {
                format!("{}*", one.id)
            } else {
                one.id.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn entries_of<'a>(page: &'a TemplatesPage, category: &str) -> Vec<&'a Template> {
    page.templates
        .iter()
        .filter(|template| template.category == category)
        .collect()
}

fn ungrouped(page: &TemplatesPage) -> Vec<&Template> {
    let known: Vec<&str> = page.categories.iter().map(|one| one.id.as_str()).collect();
    page.templates
        .iter()
        .filter(|template| !known.contains(&template.category.as_str()))
        .collect()
}

async fn list_templates(client: &ApiClient, format: Format) -> Result<()> {
    let page = client.templates().await?;

    if format.answered_in_json(&page) {
        return Ok(());
    }

    for category in &page.categories {
        let entries = entries_of(&page, &category.id);
        if entries.is_empty() {
            continue;
        }

        println!("\n{}", category.label.style(theme::strong()));
        for template in entries {
            println!(
                "  {}  {}",
                template.key.style(theme::accent()),
                template.display_name,
            );
            if !template.summary.is_empty() {
                println!("      {}", template.summary.style(theme::muted()));
            }
            if let Some(setup) = &template.setup {
                println!(
                    "      {} {}",
                    "--model".style(theme::muted()),
                    ids_of(&setup.models, &setup.default_model),
                );
                println!(
                    "      {} {}",
                    "--effort".style(theme::muted()),
                    ids_of(&setup.efforts, &setup.default_effort),
                );
                println!(
                    "      {} {}",
                    "--setup-token".style(theme::muted()),
                    if setup.token_optional {
                        "no hace falta, porque tus componentes usan el del servidor"
                    } else {
                        "obligatorio, y lo imprime `claude setup-token`"
                    }
                    .style(theme::muted()),
                );
            }
        }
    }

    let orphans = ungrouped(&page);
    if !orphans.is_empty() {
        println!("\n{}", "Otros".style(theme::strong()));
        for template in orphans {
            println!(
                "  {}  {}",
                template.key.style(theme::accent()),
                template.display_name
            );
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::api::models::TemplateCategory;
    use clap::Parser;

    use super::*;
    use crate::cli::{Cli, Command};

    fn plan() -> DeployLinkPlan {
        DeployLinkPlan {
            markdown: "[![Desplegar en Fundaia](b)](u)".to_owned(),
            html: "<a href=\"u\"><img src=\"b\"></a>".to_owned(),
        }
    }

    fn variable(origin: &str, providers: &[&str]) -> CatalogueVariable {
        CatalogueVariable {
            key: "DB".to_owned(),
            origin: origin.to_owned(),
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

    #[test]
    fn it_should_still_read_templates_alone_as_the_list() {
        let cli = Cli::try_parse_from(["fundaia", "templates"]).unwrap();
        assert!(matches!(cli.command, Command::Templates { command: None }));
    }

    #[test]
    fn it_should_read_the_template_to_show() {
        let cli = Cli::try_parse_from(["fundaia", "templates", "show", "ghost"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Templates { command: Some(TemplatesCommand::Show { key }) } if key == "ghost"
        ));
    }

    #[test]
    fn it_should_read_a_deploy_link_for_a_repository_with_its_branch_and_folder() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "deploy-link",
            "--repo",
            "pepito/tienda",
            "--branch",
            "produccion",
            "--root",
            "apps/web",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::DeployLink(DeployLinkArgs { root: Some(root), .. }) if root == "apps/web"
        ));
    }

    #[test]
    fn it_should_refuse_a_deploy_link_for_both_a_stack_and_a_repository() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "deploy-link",
            "--stack",
            "ghost",
            "--repo",
            "pepito/tienda"
        ])
        .is_err());
    }

    #[test]
    fn it_should_refuse_a_branch_without_a_repository() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "deploy-link",
            "--stack",
            "ghost",
            "--branch",
            "main"
        ])
        .is_err());
    }

    #[test]
    fn it_should_refuse_a_deploy_link_with_nothing_to_deploy() {
        assert!(Cli::try_parse_from(["fundaia", "deploy-link"]).is_err());
    }

    #[test]
    fn it_should_draw_the_dark_button_unless_told_otherwise() {
        let cli = Cli::try_parse_from(["fundaia", "deploy-link", "--stack", "ghost"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::DeployLink(DeployLinkArgs { theme, .. }) if theme == "oscuro"
        ));
    }

    fn option(id: &str) -> crate::api::models::ClaudeOption {
        crate::api::models::ClaudeOption {
            id: id.to_owned(),
            label: id.to_owned(),
            summary: String::new(),
        }
    }

    fn template(key: &str, category: &str) -> Template {
        Template {
            key: key.to_owned(),
            display_name: key.to_owned(),
            image: String::new(),
            category: category.to_owned(),
            summary: String::new(),
            memory_mb: 512,
            setup: None,
        }
    }

    fn catalogue() -> TemplatesPage {
        TemplatesPage {
            templates: vec![
                template("postgres-16", "data"),
                template("traefik-3", "traffic"),
                template("something-new", "quantum"),
            ],
            categories: vec![TemplateCategory {
                id: "data".to_owned(),
                label: "Datos".to_owned(),
                summary: String::new(),
            }],
        }
    }

    #[test]
    fn it_should_group_a_component_under_its_own_category() {
        assert_eq!(entries_of(&catalogue(), "data").len(), 1);
    }

    #[test]
    fn it_should_leave_a_category_with_nothing_in_it_empty() {
        assert!(entries_of(&catalogue(), "agents").is_empty());
    }

    #[test]
    fn it_should_still_list_a_component_whose_category_it_does_not_know() {
        let page = catalogue();
        assert_eq!(ungrouped(&page).len(), 2);
    }

    #[test]
    fn it_should_mark_the_default_among_the_ids() {
        let ids = ids_of(&[option("low"), option("high"), option("max")], "high");
        assert_eq!(ids, "low, high*, max");
    }
}
