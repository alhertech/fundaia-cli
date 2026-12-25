use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::ApiClient;
use crate::commands::flags::either;
use crate::output::Format;

#[derive(Args)]
pub struct ChatArgs {
    #[command(subcommand)]
    pub command: Option<ChatCommand>,

    /// El proyecto, por su id, slug o nombre. Sin él, el único que ves.
    #[arg(long, global = true, value_name = "PROYECTO")]
    pub project: Option<String>,
}

#[derive(Subcommand)]
pub enum ChatCommand {
    /// Lo que no has leído en cada proyecto, por canal, y los últimos mensajes
    /// que te mencionan.
    Inbox,

    /// Los canales de un proyecto con lo que no has leído, los archivados y el
    /// equipo al que puedes mencionar.
    Channels,

    /// Los últimos mensajes de un canal (#general si no dices cuál), del más
    /// antiguo al más nuevo, o un hilo entero con --thread. Leer no marca nada
    /// como leído salvo con --mark-read.
    Read(ChatReadArgs),

    /// Escribe un mensaje en Markdown con tu nombre, en un canal o en un hilo.
    /// `-` lee el texto de la entrada estándar.
    Send(ChatSendArgs),

    /// Cambia el texto de un mensaje tuyo. `-` lo lee de la entrada estándar.
    Edit {
        /// El mensaje (msg_…).
        message: String,

        /// El texto nuevo.
        #[arg(required = true, value_name = "TEXTO")]
        text: Vec<String>,
    },

    /// Borra un mensaje tuyo (nadie más puede). En su sitio queda "mensaje
    /// borrado", sus respuestas siguen y a los 30 días su texto se borra del todo.
    Delete {
        /// El mensaje (msg_…).
        message: String,

        /// El id del mensaje, repetido.
        #[arg(long, value_name = "MENSAJE")]
        confirm: Option<String>,
    },

    /// Pon tu reacción a un mensaje, o quítala si ya estaba. Puede ser 👍 🎉 ❤️ 👀 🚀 😂 🙏 o ✅.
    React {
        /// El mensaje (msg_…).
        message: String,

        emoji: String,
    },

    /// Fija un mensaje en su canal (una decisión, un enlace que todos buscan), o
    /// quítalo con --unpin.
    Pin {
        /// El mensaje (msg_…).
        message: String,

        /// Deja de fijarlo.
        #[arg(long)]
        unpin: bool,
    },

    /// Busca palabras en todos los canales de un proyecto, lo más nuevo primero.
    Search {
        #[arg(required = true, value_name = "PALABRAS")]
        words: Vec<String>,
    },

    /// Abre un canal, con un nombre de minúsculas, números y guiones (frontend, incidencias).
    ChannelAdd(ChatChannelAddArgs),

    /// Renombra un canal, cambia su tema o de qué avisa, o archívalo y
    /// recupéralo. #general no cambia de nombre ni se archiva.
    ChannelEdit(ChatChannelEditArgs),
}

#[derive(Args)]
pub struct ChatReadArgs {
    /// El canal, por nombre (con o sin #) o id. general si no dices cuál.
    #[arg(value_name = "CANAL")]
    pub channel: Option<String>,

    /// Los mensajes anteriores a este (msg_…), para leer hacia atrás.
    #[arg(long, value_name = "MENSAJE", conflicts_with = "thread")]
    pub before: Option<String>,

    /// Cuántos mensajes, como mucho.
    #[arg(long, value_name = "N", conflicts_with = "thread")]
    pub limit: Option<u32>,

    /// Un hilo entero, con el mensaje y todas sus respuestas.
    #[arg(long, value_name = "MENSAJE", conflicts_with = "channel")]
    pub thread: Option<String>,

    /// Marca como leído lo que muestra.
    #[arg(long)]
    pub mark_read: bool,
}

#[derive(Args)]
pub struct ChatSendArgs {
    /// El mensaje, en Markdown; `-` lo lee de la entrada estándar.
    #[arg(required = true, value_name = "TEXTO")]
    pub text: Vec<String>,

    /// El canal, por nombre o id. general si no dices cuál; con --thread, el
    /// del hilo.
    #[arg(long, value_name = "CANAL")]
    pub channel: Option<String>,

    /// Responde en el hilo de este mensaje (msg_…).
    #[arg(long, value_name = "MENSAJE")]
    pub thread: Option<String>,
}

#[derive(Args)]
pub struct ChatChannelAddArgs {
    #[arg(value_name = "NOMBRE")]
    pub name: String,

    /// De qué va el canal, en una línea.
    #[arg(long)]
    pub topic: Option<String>,

    /// Qué le cuenta Fundaia, que puede ser all (despliegues, caídas, monitores,
    /// alertas), failures (solo lo que falla) o none (nada, lo normal).
    #[arg(long, value_parser = ["all", "failures", "none"])]
    pub announces: Option<String>,
}

#[derive(Args)]
pub struct ChatChannelEditArgs {
    /// El canal, por nombre o id.
    #[arg(value_name = "CANAL")]
    pub channel: String,

    /// Su nombre nuevo.
    #[arg(long)]
    pub name: Option<String>,

    /// Su tema nuevo; '' lo deja sin tema.
    #[arg(long)]
    pub topic: Option<String>,

    /// all, failures o none.
    #[arg(long, value_parser = ["all", "failures", "none"])]
    pub announces: Option<String>,

    /// Archívalo, para que deje de salir en la lista y nadie escriba en él.
    #[arg(long, conflicts_with = "restore")]
    pub archive: bool,

    /// Recupera un canal archivado.
    #[arg(long)]
    pub restore: bool,
}

pub async fn run(client: &ApiClient, args: ChatArgs, format: Format) -> Result<()> {
    let project = args.project.as_deref();
    match args.command {
        None if project.is_some() => super::channels(client, project, format).await,
        None | Some(ChatCommand::Inbox) => super::inbox(client, format).await,
        Some(ChatCommand::Channels) => super::channels(client, project, format).await,
        Some(ChatCommand::Read(read)) => {
            super::read(
                client,
                &super::ReadRequest {
                    project,
                    channel: read.channel.as_deref(),
                    before: read.before.as_deref(),
                    limit: read.limit,
                    thread: read.thread.as_deref(),
                    mark_read: read.mark_read,
                },
                format,
            )
            .await
        }
        Some(ChatCommand::Send(send)) => {
            super::send(
                client,
                &super::Outgoing {
                    project,
                    channel: send.channel.as_deref(),
                    thread: send.thread.as_deref(),
                    words: &send.text,
                },
                format,
            )
            .await
        }
        Some(ChatCommand::Edit { message, text }) => {
            super::edit(client, project, &message, &text, format).await
        }
        Some(ChatCommand::Delete { message, confirm }) => {
            super::delete(client, project, &message, confirm.as_deref(), format).await
        }
        Some(ChatCommand::React { message, emoji }) => {
            super::react(client, project, &message, &emoji, format).await
        }
        Some(ChatCommand::Pin { message, unpin }) => {
            super::pin(client, project, &message, unpin, format).await
        }
        Some(ChatCommand::Search { words }) => super::search(client, project, &words, format).await,
        Some(ChatCommand::ChannelAdd(channel)) => {
            super::add_channel(
                client,
                project,
                &super::ChannelDraft {
                    name: &channel.name,
                    topic: channel.topic.as_deref(),
                    announces: channel.announces.as_deref(),
                },
                format,
            )
            .await
        }
        Some(ChatCommand::ChannelEdit(channel)) => {
            super::edit_channel(
                client,
                project,
                &channel.channel,
                &super::ChannelChange {
                    name: channel.name.as_deref(),
                    topic: channel.topic.as_deref(),
                    announces: channel.announces.as_deref(),
                    archived: either(channel.archive, channel.restore),
                },
                format,
            )
            .await
        }
    }
}
