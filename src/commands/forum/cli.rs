use anyhow::Result;
use clap::{Args, Subcommand};

use crate::api::client::{ApiClient, ForumQuery};
use crate::commands::flags::either;
use crate::output::Format;

#[derive(Args)]
pub struct ForumArgs {
    #[command(subcommand)]
    pub command: Option<ForumCommand>,

    /// Only one category (anuncios, ayuda, ideas, proyectos or general).
    #[arg(long, value_name = "CATEGORIA")]
    pub category: Option<String>,

    /// recent (last activity, the default), top (votes) or unanswered (no reply
    /// yet, or a question without an accepted answer).
    #[arg(long, value_parser = ["recent", "top", "unanswered"])]
    pub sort: Option<String>,

    /// Words to look for in titles and bodies.
    #[arg(long)]
    pub search: Option<String>,

    /// Which page of twenty, from 1.
    #[arg(long)]
    pub page: Option<u32>,
}

#[derive(Subcommand)]
pub enum ForumCommand {
    /// One conversation in full, with its message, every reply and its votes,
    /// and the answer that solved it. Takes the id (thr_…) or the forum
    /// address.
    Show { thread: String },

    /// Open a conversation. The message comes from --body, --file or stdin.
    Post(ForumPostArgs),

    /// Reply to a conversation. The message comes from --body, --file or stdin.
    Reply(ForumReplyArgs),

    /// Vote for a conversation (thr_…) or a reply (rpl_…); voting again takes
    /// the vote back. Your own posts cannot be voted.
    Vote { post: String },

    /// Mark the reply that solves an ayuda question. Only whoever asked or an
    /// owner of the instance may.
    Solve {
        thread: String,

        /// The reply that solves it (rpl_…).
        reply: Option<String>,

        /// Unmark the accepted answer instead.
        #[arg(long, conflicts_with = "reply")]
        clear: bool,
    },

    /// Pin a conversation, lock it to replies or hide it (instance owner only).
    Moderate(ForumModerateArgs),
}

#[derive(Args)]
pub struct ForumPostArgs {
    /// anuncios (instance owner only), ayuda, ideas, proyectos or general.
    #[arg(long, value_name = "CATEGORIA")]
    pub category: String,

    /// What someone with the same question would search, in 5 to 120 characters.
    #[arg(long)]
    pub title: String,

    /// The message, in Markdown.
    #[arg(long, conflicts_with = "file")]
    pub body: Option<String>,

    /// Read the message from this file.
    #[arg(long)]
    pub file: Option<std::path::PathBuf>,
}

#[derive(Args)]
pub struct ForumReplyArgs {
    pub thread: String,

    /// The reply, in Markdown.
    #[arg(long, conflicts_with = "file")]
    pub body: Option<String>,

    /// Read the reply from this file.
    #[arg(long)]
    pub file: Option<std::path::PathBuf>,
}

#[derive(Args)]
pub struct ForumModerateArgs {
    pub thread: String,

    /// Pin it to the top of its lists.
    #[arg(long, conflicts_with = "unpin")]
    pub pin: bool,

    /// Stop pinning it.
    #[arg(long)]
    pub unpin: bool,

    /// Close it to new replies and edits.
    #[arg(long, conflicts_with = "unlock")]
    pub lock: bool,

    /// Open it to replies again.
    #[arg(long)]
    pub unlock: bool,

    /// Hide it from everyone but the instance's owners, and from search engines.
    #[arg(long, conflicts_with = "unhide")]
    pub hide: bool,

    /// Show it again.
    #[arg(long)]
    pub unhide: bool,
}

pub async fn run(client: &ApiClient, args: ForumArgs, format: Format) -> Result<()> {
    match args.command {
        None => {
            super::list(
                client,
                &ForumQuery {
                    category: args.category.as_deref(),
                    sort: args.sort.as_deref(),
                    search: args.search.as_deref(),
                    page: args.page,
                },
                format,
            )
            .await
        }
        Some(ForumCommand::Show { thread }) => super::show(client, &thread, format).await,
        Some(ForumCommand::Post(post)) => {
            super::post(
                client,
                super::ForumDraft {
                    category: &post.category,
                    title: &post.title,
                    body: post.body.as_deref(),
                    file: post.file.as_deref(),
                },
                format,
            )
            .await
        }
        Some(ForumCommand::Reply(reply)) => {
            super::reply(
                client,
                &reply.thread,
                reply.body.as_deref(),
                reply.file.as_deref(),
                format,
            )
            .await
        }
        Some(ForumCommand::Vote { post }) => super::vote(client, &post, format).await,
        Some(ForumCommand::Solve {
            thread,
            reply,
            clear,
        }) => super::solve(client, &thread, reply.as_deref(), clear, format).await,
        Some(ForumCommand::Moderate(moderation)) => {
            super::moderate(
                client,
                &moderation.thread,
                &super::ForumModeration {
                    pinned: either(moderation.pin, moderation.unpin),
                    locked: either(moderation.lock, moderation.unlock),
                    hidden: either(moderation.hide, moderation.unhide),
                },
                format,
            )
            .await
        }
    }
}
