use anyhow::Result;
use clap::{Args, Subcommand};

use super::{column_key, priority_key, CardChange, CardDraft};
use crate::api::client::{ApiClient, BoardFilter};
use crate::commands::team::{body_from, text_of};
use crate::output::Format;

#[derive(Args)]
pub struct BoardArgs {
    #[command(subcommand)]
    pub command: Option<BoardCommand>,

    /// El proyecto, por su id, slug o nombre. Sin él, el único que ves.
    #[arg(long, global = true, value_name = "PROYECTO")]
    pub project: Option<String>,

    /// Solo las tarjetas de alguien, que puede ser me, nadie (sin asignar), un
    /// email, un login o un nombre.
    #[arg(long, value_name = "PERSONA")]
    pub assignee: Option<String>,

    /// Solo las que llevan esta etiqueta.
    #[arg(long, value_name = "ETIQUETA")]
    pub label: Option<String>,

    /// Solo las de un servicio.
    #[arg(long, value_name = "SERVICIO")]
    pub service: Option<String>,

    /// Palabras del título o de la descripción, o un T-12.
    #[arg(long, value_name = "PALABRAS")]
    pub search: Option<String>,
}

#[derive(Subcommand)]
pub enum BoardCommand {
    /// Una tarjeta entera, con su descripción y su historia (movimientos,
    /// asignaciones, comentarios y los despliegues que la nombraron).
    Show {
        /// T-12, 12 o su id (crd_…).
        card: String,
    },

    /// Añade una tarjeta (a Por hacer si no dices otra columna) y dice su T-n.
    Add(BoardAddArgs),

    /// Mueve una tarjeta de columna, a todo, doing, review o done (o por-hacer,
    /// en-curso, revision, hecho).
    Move {
        /// T-12, 12 o su id (crd_…).
        card: String,

        #[arg(value_name = "COLUMNA")]
        column: String,

        /// Su sitio en la columna, desde 0 arriba del todo.
        #[arg(long, value_name = "N")]
        position: Option<u32>,
    },

    /// Cambia lo que pases y deja el resto como está.
    Edit(BoardEditArgs),

    /// Archiva una tarjeta, que sale del tablero hasta que `board restore` la devuelve.
    Archive {
        /// T-12, 12 o su id (crd_…).
        card: String,
    },

    /// Devuelve al tablero una tarjeta archivada.
    Restore {
        /// T-12, 12 o su id (crd_…).
        card: String,
    },

    /// Añade un comentario en Markdown a la historia de una tarjeta. `-` lo lee
    /// de la entrada estándar.
    Comment {
        /// T-12, 12 o su id (crd_…).
        card: String,

        #[arg(required = true, value_name = "TEXTO")]
        text: Vec<String>,
    },

    /// Las tarjetas archivadas del proyecto.
    Archived,
}

#[derive(Args)]
pub struct BoardAddArgs {
    /// El título.
    #[arg(required = true, value_name = "TÍTULO")]
    pub title: Vec<String>,

    /// todo, doing, review o done (o por-hacer, en-curso, revision, hecho).
    #[arg(long, value_name = "COLUMNA")]
    pub column: Option<String>,

    /// low, normal, high o urgent (o baja, alta, urgente). normal si no dices.
    #[arg(long, value_name = "PRIORIDAD")]
    pub priority: Option<String>,

    /// Quién la lleva, que puede ser me, un email, un login o un nombre del equipo.
    #[arg(long, value_name = "PERSONA")]
    pub assignee: Option<String>,

    /// El servicio del que va, por su id, slug o nombre.
    #[arg(long, value_name = "SERVICIO")]
    pub service: Option<String>,

    /// Una etiqueta (bug, frontend, cliente); repite la opción o sepáralas con
    /// comas.
    #[arg(long = "label", value_name = "ETIQUETA", value_delimiter = ',')]
    pub labels: Option<Vec<String>>,

    /// Para cuándo, como 2026-11-03.
    #[arg(long, value_name = "FECHA")]
    pub due: Option<String>,

    /// La descripción, en Markdown; `-` la lee de la entrada estándar.
    #[arg(long, value_name = "TEXTO")]
    pub body: Option<String>,

    /// Hazla de un mensaje del chat (msg_…). Lo copia como descripción, un fallo
    /// pasa a prioridad alta con su servicio, y el canal se entera.
    #[arg(long, value_name = "MENSAJE")]
    pub from_message: Option<String>,
}

#[derive(Args)]
pub struct BoardEditArgs {
    /// T-12, 12 o su id (crd_…).
    pub card: String,

    /// El título nuevo.
    #[arg(long, value_name = "TÍTULO")]
    pub title: Option<String>,

    /// La descripción nueva, en Markdown; `-` la lee de la entrada estándar.
    #[arg(long, value_name = "TEXTO")]
    pub body: Option<String>,

    /// low, normal, high o urgent (o baja, alta, urgente).
    #[arg(long, value_name = "PRIORIDAD")]
    pub priority: Option<String>,

    /// Quién la lleva; '' la deja sin nadie.
    #[arg(long, value_name = "PERSONA")]
    pub assignee: Option<String>,

    /// El servicio del que va; '' la desvincula.
    #[arg(long, value_name = "SERVICIO")]
    pub service: Option<String>,

    /// Todas sus etiquetas, que sustituyen a las que tiene; '' las quita.
    #[arg(long = "label", value_name = "ETIQUETA", value_delimiter = ',')]
    pub labels: Option<Vec<String>>,

    /// Para cuándo, como 2026-11-03; '' quita la fecha.
    #[arg(long, value_name = "FECHA")]
    pub due: Option<String>,
}

pub fn chosen_key(
    given: Option<&str>,
    key_of: fn(&str) -> Result<&'static str>,
) -> Result<Option<&'static str>> {
    given.map(key_of).transpose()
}

pub async fn run(client: &ApiClient, args: BoardArgs, format: Format) -> Result<()> {
    let project = args.project.as_deref();
    match args.command {
        None => {
            super::list(
                client,
                project,
                &BoardFilter {
                    assignee: args.assignee.as_deref(),
                    label: args.label.as_deref(),
                    service: args.service.as_deref(),
                    search: args.search.as_deref(),
                },
                format,
            )
            .await
        }
        Some(BoardCommand::Show { card }) => super::show(client, project, &card, format).await,
        Some(BoardCommand::Add(add)) => {
            let body = body_from(add.body.as_deref())?;
            super::add(
                client,
                project,
                &CardDraft {
                    title: text_of(&add.title)?,
                    body: body.as_deref(),
                    column: chosen_key(add.column.as_deref(), column_key)?,
                    priority: chosen_key(add.priority.as_deref(), priority_key)?,
                    assignee: add.assignee.as_deref(),
                    service: add.service.as_deref(),
                    labels: add.labels.as_deref(),
                    due: add.due.as_deref(),
                    message: add.from_message.as_deref(),
                },
                format,
            )
            .await
        }
        Some(BoardCommand::Move {
            card,
            column,
            position,
        }) => {
            let change = CardChange {
                column: Some(column_key(&column)?),
                position,
                ..CardChange::default()
            };
            super::change(client, project, &card, &change, format).await
        }
        Some(BoardCommand::Edit(edit)) => {
            let body = body_from(edit.body.as_deref())?;
            let change = CardChange {
                title: edit.title.as_deref(),
                body: body.as_deref(),
                priority: chosen_key(edit.priority.as_deref(), priority_key)?,
                assignee: edit.assignee.as_deref(),
                service: edit.service.as_deref(),
                labels: edit.labels.as_deref(),
                due: edit.due.as_deref(),
                ..CardChange::default()
            };
            super::change(client, project, &edit.card, &change, format).await
        }
        Some(BoardCommand::Archive { card }) => {
            super::archive(client, project, &card, format).await
        }
        Some(BoardCommand::Restore { card }) => {
            let change = CardChange {
                archived: Some(false),
                ..CardChange::default()
            };
            super::change(client, project, &card, &change, format).await
        }
        Some(BoardCommand::Comment { card, text }) => {
            super::comment(client, project, &card, &text, format).await
        }
        Some(BoardCommand::Archived) => super::archived(client, project, format).await,
    }
}
