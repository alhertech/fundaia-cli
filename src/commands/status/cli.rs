use anyhow::Result;
use clap::{Args, Subcommand};

use super::StatusTarget;
use crate::api::client::ApiClient;
use crate::commands::visibility;
use crate::output::Format;

#[derive(Args)]
pub struct StatusPageArgs {
    #[arg(required = true)]
    pub project: Option<String>,

    #[arg(value_parser = ["on", "off"])]
    pub switch: Option<String>,

    /// The time zone its times are shown in, such as `Europe/Madrid`, the default.
    #[arg(long)]
    pub timezone: Option<String>,

    #[command(subcommand)]
    pub command: Option<ProjectStatusCommand>,

    /// The heading visitors see; the project's name when empty.
    #[arg(long)]
    pub title: Option<String>,

    /// The services to show, by name and in order, separated by commas, as in
    /// `--services web,api`.
    #[arg(long)]
    pub services: Option<String>,

    /// Give it a new address. The old link stops working at once.
    #[arg(long)]
    pub rotate: bool,
}

#[derive(Subcommand)]
pub enum ProjectStatusCommand {
    /// Incidents on the page. Open one, post how it goes, resolve it.
    Incident {
        #[command(subcommand)]
        command: ProjectIncidentCommand,
    },

    /// Scheduled maintenance on the page.
    Maintenance {
        #[command(subcommand)]
        command: ProjectMaintenanceCommand,
    },
}

#[derive(Subcommand)]
pub enum ProjectIncidentCommand {
    /// The incidents of the last 90 days, open ones first, with their latest updates.
    List { project: String },

    /// Post an incident at once, as a banner on the page and an entry in its feed.
    Open {
        project: String,

        #[command(flatten)]
        incident: IncidentFields,
    },

    /// Post an update with a state and what visitors should know.
    Update {
        project: String,

        /// Its id (`sin_…`) or its exact title.
        incident: String,

        #[command(flatten)]
        update: UpdateFields,
    },

    /// Close it with a last update; the banner goes.
    Resolve {
        project: String,
        incident: String,

        /// What to say; a short sentence that everything works again by default.
        #[arg(long)]
        message: Option<String>,
    },

    /// Delete it and its timeline, as if it had never been posted.
    Rm { project: String, incident: String },
}

#[derive(Subcommand)]
pub enum ProjectMaintenanceCommand {
    /// Upcoming, running and recent maintenance windows.
    List { project: String },

    /// Announce a window. While it runs, what it names reads "En mantenimiento"
    /// and does not count against uptime.
    Add {
        project: String,

        #[command(flatten)]
        window: MaintenanceFields,
    },

    /// Cancel an upcoming window, or end a running one now.
    Cancel {
        project: String,

        /// Its id (`smt_…`) or its exact title.
        maintenance: String,
    },
}

#[derive(Subcommand)]
pub enum StatusTimelineCommand {
    /// The platform's incidents. Open one, post how it goes, resolve it. Owner only.
    Incident {
        #[command(subcommand)]
        command: PlatformIncidentCommand,
    },

    /// The platform's scheduled maintenance. Owner only.
    Maintenance {
        #[command(subcommand)]
        command: PlatformMaintenanceCommand,
    },
}

#[derive(Subcommand)]
pub enum PlatformIncidentCommand {
    /// The incidents of the last 90 days, with their latest updates.
    List,

    /// Post an incident on /estado at once.
    Open {
        #[command(flatten)]
        incident: IncidentFields,

        #[command(flatten)]
        english: EnglishFields,
    },

    /// Post an update with a state and what visitors should know.
    Update {
        /// Its id (`sin_…`) or its exact title.
        incident: String,

        #[command(flatten)]
        update: UpdateFields,

        #[command(flatten)]
        english: EnglishFields,
    },

    /// Close it with a last update.
    Resolve {
        incident: String,

        #[arg(long)]
        message: Option<String>,

        #[command(flatten)]
        english: EnglishFields,
    },

    /// Delete it and its timeline.
    Rm { incident: String },
}

#[derive(Subcommand)]
pub enum PlatformMaintenanceCommand {
    /// Upcoming, running and recent maintenance windows.
    List,

    /// Announce a window on /estado.
    Add {
        #[command(flatten)]
        window: MaintenanceFields,

        #[command(flatten)]
        english: EnglishFields,
    },

    /// Correct what an announced window says while it has not ended. Its dates
    /// and what it affects stay as they are.
    Edit {
        /// Its id (`smt_…`) or its exact title.
        maintenance: String,

        #[command(flatten)]
        words: MaintenanceWordsFields,
    },

    /// Cancel an upcoming window, or end a running one now.
    Cancel { maintenance: String },
}

#[derive(Args)]
pub struct EnglishFields {
    /// The title in English, for /en/status, which shows the Spanish one without it.
    #[arg(long)]
    pub english_title: Option<String>,

    /// The message in English, for /en/status, which shows the Spanish one without it.
    #[arg(long)]
    pub english_message: Option<String>,
}

#[derive(Args)]
#[group(required = true, multiple = true)]
pub struct MaintenanceWordsFields {
    /// The new title.
    #[arg(long)]
    pub title: Option<String>,

    /// The new message; an empty one removes it.
    #[arg(long)]
    pub message: Option<String>,

    /// The new title in English; an empty one removes it.
    #[arg(long)]
    pub english_title: Option<String>,

    /// The new message in English; an empty one removes it.
    #[arg(long)]
    pub english_message: Option<String>,
}

#[derive(Args)]
pub struct IncidentFields {
    /// What is happening, in one line.
    #[arg(long)]
    pub title: String,

    /// What visitors read first, in Markdown-lite (**bold**, `code`, - lists, links).
    #[arg(long)]
    pub message: String,

    /// How bad it reads, which is none, minor (the default), major or critical.
    #[arg(long, value_parser = ["none", "minor", "major", "critical"])]
    pub impact: Option<String>,

    /// What it affects, by name and separated by commas; the whole page when omitted.
    #[arg(long)]
    pub services: Option<String>,

    /// investigating (the default), identified or monitoring.
    #[arg(long, value_parser = ["investigating", "identified", "monitoring"])]
    pub state: Option<String>,
}

#[derive(Args)]
pub struct UpdateFields {
    #[arg(long)]
    pub message: String,

    /// The state from now on; `resolved` closes it, anything else reopens a resolved one.
    #[arg(long, value_parser = ["investigating", "identified", "monitoring", "resolved"])]
    pub state: Option<String>,

    /// A new impact, to escalate it or calm it.
    #[arg(long, value_parser = ["none", "minor", "major", "critical"])]
    pub impact: Option<String>,
}

#[derive(Args)]
pub struct MaintenanceFields {
    /// What will be done, in one line.
    #[arg(long)]
    pub title: String,

    /// When it ends, as a moment in the page's time zone (`2026-10-21 04:00`),
    /// one with a zone, or a duration from the start (`2h`). Seven days at
    /// most.
    #[arg(long)]
    pub ends: String,

    /// When it starts, the same way; now when omitted.
    #[arg(long)]
    pub starts: Option<String>,

    /// What it affects, by name and separated by commas; the whole page when omitted.
    #[arg(long)]
    pub services: Option<String>,

    #[arg(long)]
    pub message: Option<String>,
}

pub async fn platform(
    client: &ApiClient,
    command: Option<StatusTimelineCommand>,
    format: Format,
) -> Result<()> {
    match command {
        None => super::platform(client, format).await,
        Some(StatusTimelineCommand::Incident { command }) => {
            platform_incident(client, command, format).await
        }
        Some(StatusTimelineCommand::Maintenance { command }) => {
            platform_maintenance(client, command, format).await
        }
    }
}

impl From<MaintenanceWordsFields> for super::MaintenanceWords {
    fn from(fields: MaintenanceWordsFields) -> Self {
        Self {
            title: fields.title,
            message: fields.message,
            english: super::English {
                title: fields.english_title,
                message: fields.english_message,
            },
        }
    }
}

impl From<EnglishFields> for super::English {
    fn from(fields: EnglishFields) -> Self {
        Self {
            title: fields.english_title,
            message: fields.english_message,
        }
    }
}

pub fn incident_draft(fields: IncidentFields, english: super::English) -> super::IncidentDraft {
    super::IncidentDraft {
        title: fields.title,
        impact: fields.impact,
        services: fields.services.as_deref().map(visibility::services_of),
        state: fields.state,
        message: fields.message,
        english,
    }
}

pub fn update_body(fields: &UpdateFields, english: &super::English) -> serde_json::Value {
    super::update_body(
        fields.state.as_deref(),
        &fields.message,
        fields.impact.as_deref(),
        english,
    )
}

pub fn maintenance_draft(
    fields: MaintenanceFields,
    english: super::English,
) -> super::MaintenanceDraft {
    super::MaintenanceDraft {
        title: fields.title,
        starts: fields.starts,
        ends: fields.ends,
        services: fields.services.as_deref().map(visibility::services_of),
        message: fields.message,
        english,
    }
}

async fn project_incident(
    client: &ApiClient,
    command: ProjectIncidentCommand,
    format: Format,
) -> Result<()> {
    match command {
        ProjectIncidentCommand::List { project } => {
            super::incidents(client, StatusTarget::Project(&project), format).await
        }
        ProjectIncidentCommand::Open { project, incident } => {
            super::open_incident(
                client,
                StatusTarget::Project(&project),
                incident_draft(incident, super::English::default()),
                format,
            )
            .await
        }
        ProjectIncidentCommand::Update {
            project,
            incident,
            update,
        } => {
            super::update_incident(
                client,
                StatusTarget::Project(&project),
                &incident,
                update_body(&update, &super::English::default()),
                format,
            )
            .await
        }
        ProjectIncidentCommand::Resolve {
            project,
            incident,
            message,
        } => {
            super::resolve_incident(
                client,
                StatusTarget::Project(&project),
                &incident,
                super::resolve_body(message.as_deref(), &super::English::default()),
                format,
            )
            .await
        }
        ProjectIncidentCommand::Rm { project, incident } => {
            super::remove_incident(client, StatusTarget::Project(&project), &incident, format).await
        }
    }
}

async fn project_maintenance(
    client: &ApiClient,
    command: ProjectMaintenanceCommand,
    format: Format,
) -> Result<()> {
    match command {
        ProjectMaintenanceCommand::List { project } => {
            super::maintenance(client, StatusTarget::Project(&project), format).await
        }
        ProjectMaintenanceCommand::Add { project, window } => {
            super::schedule_maintenance(
                client,
                StatusTarget::Project(&project),
                maintenance_draft(window, super::English::default()),
                format,
            )
            .await
        }
        ProjectMaintenanceCommand::Cancel {
            project,
            maintenance,
        } => {
            super::cancel_maintenance(
                client,
                StatusTarget::Project(&project),
                &maintenance,
                format,
            )
            .await
        }
    }
}

async fn platform_incident(
    client: &ApiClient,
    command: PlatformIncidentCommand,
    format: Format,
) -> Result<()> {
    match command {
        PlatformIncidentCommand::List => {
            super::incidents(client, StatusTarget::Platform, format).await
        }
        PlatformIncidentCommand::Open { incident, english } => {
            super::open_incident(
                client,
                StatusTarget::Platform,
                incident_draft(incident, english.into()),
                format,
            )
            .await
        }
        PlatformIncidentCommand::Update {
            incident,
            update,
            english,
        } => {
            super::update_incident(
                client,
                StatusTarget::Platform,
                &incident,
                update_body(&update, &english.into()),
                format,
            )
            .await
        }
        PlatformIncidentCommand::Resolve {
            incident,
            message,
            english,
        } => {
            super::resolve_incident(
                client,
                StatusTarget::Platform,
                &incident,
                super::resolve_body(message.as_deref(), &english.into()),
                format,
            )
            .await
        }
        PlatformIncidentCommand::Rm { incident } => {
            super::remove_incident(client, StatusTarget::Platform, &incident, format).await
        }
    }
}

async fn platform_maintenance(
    client: &ApiClient,
    command: PlatformMaintenanceCommand,
    format: Format,
) -> Result<()> {
    match command {
        PlatformMaintenanceCommand::List => {
            super::maintenance(client, StatusTarget::Platform, format).await
        }
        PlatformMaintenanceCommand::Add { window, english } => {
            super::schedule_maintenance(
                client,
                StatusTarget::Platform,
                maintenance_draft(window, english.into()),
                format,
            )
            .await
        }
        PlatformMaintenanceCommand::Edit { maintenance, words } => {
            super::correct_maintenance(client, &maintenance, words.into(), format).await
        }
        PlatformMaintenanceCommand::Cancel { maintenance } => {
            super::cancel_maintenance(client, StatusTarget::Platform, &maintenance, format).await
        }
    }
}

pub async fn project(client: &ApiClient, args: StatusPageArgs, format: Format) -> Result<()> {
    match args.command {
        Some(ProjectStatusCommand::Incident { command }) => {
            project_incident(client, command, format).await
        }
        Some(ProjectStatusCommand::Maintenance { command }) => {
            project_maintenance(client, command, format).await
        }
        None => {
            visibility::status_page(
                client,
                visibility::StatusPageRequest {
                    project: args.project.as_deref().unwrap_or_default(),
                    switch: args.switch.as_deref().map(|word| word == "on"),
                    title: args.title,
                    services: args.services.as_deref().map(visibility::services_of),
                    rotate: args.rotate,
                    timezone: args.timezone,
                },
                format,
            )
            .await
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;

    #[test]
    fn it_should_still_read_a_project_and_a_switch_for_the_status_page() {
        let cli = Cli::try_parse_from(["fundaia", "status-page", "tienda", "on"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::StatusPage(StatusPageArgs {
                project: Some(_),
                command: None,
                ..
            })
        ));
    }

    #[test]
    fn it_should_read_status_page_incident_open_as_an_incident() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "status-page",
            "incident",
            "open",
            "tienda",
            "--title",
            "API lenta",
            "--message",
            "Mirando.",
            "--impact",
            "major",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::StatusPage(StatusPageArgs {
                command: Some(ProjectStatusCommand::Incident {
                    command: ProjectIncidentCommand::Open { .. }
                }),
                ..
            })
        ));
    }

    #[test]
    fn it_should_refuse_an_impact_it_does_not_know() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "status-page",
            "incident",
            "open",
            "tienda",
            "--title",
            "x",
            "--message",
            "y",
            "--impact",
            "terrible",
        ])
        .is_err());
    }

    #[test]
    fn it_should_read_platform_status_alone_as_a_read() {
        let cli = Cli::try_parse_from(["fundaia", "platform-status"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::PlatformStatus { command: None }
        ));
    }

    #[test]
    fn it_should_read_a_platform_maintenance_with_its_end() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "platform-status",
            "maintenance",
            "add",
            "--title",
            "Reinicio",
            "--ends",
            "30m",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::PlatformStatus {
                command: Some(StatusTimelineCommand::Maintenance {
                    command: PlatformMaintenanceCommand::Add { .. }
                })
            }
        ));
    }

    #[test]
    fn it_should_read_the_english_of_a_platform_incident() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "platform-status",
            "incident",
            "open",
            "--title",
            "Va lento",
            "--message",
            "Mirando.",
            "--english-title",
            "Running slowly",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::PlatformStatus {
                command: Some(StatusTimelineCommand::Incident {
                    command: PlatformIncidentCommand::Open {
                        english: EnglishFields {
                            english_title: Some(_),
                            english_message: None,
                        },
                        ..
                    }
                })
            }
        ));
    }

    #[test]
    fn it_should_give_no_english_to_the_page_of_a_project() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "status-page",
            "incident",
            "open",
            "tienda",
            "--title",
            "Va lento",
            "--message",
            "Mirando.",
            "--english-title",
            "Running slowly",
        ])
        .is_err());
    }

    #[test]
    fn it_should_correct_a_platform_maintenance_with_one_of_its_words() {
        let cli = Cli::try_parse_from([
            "fundaia",
            "platform-status",
            "maintenance",
            "edit",
            "smt_1",
            "--english-title",
            "Restart",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::PlatformStatus {
                command: Some(StatusTimelineCommand::Maintenance {
                    command: PlatformMaintenanceCommand::Edit { .. }
                })
            }
        ));
    }

    #[test]
    fn it_should_not_correct_a_platform_maintenance_with_nothing() {
        assert!(Cli::try_parse_from([
            "fundaia",
            "platform-status",
            "maintenance",
            "edit",
            "smt_1",
        ])
        .is_err());
    }
}
