use std::io::{IsTerminal, Read};
use std::path::Path;

use anyhow::{Context, Result};
use owo_colors::OwoColorize;
use serde_json::{Map, Value};

use crate::api::client::{ApiClient, ForumQuery};
use crate::api::models::{ForumAuthor, ForumReply, ForumThread};
use crate::exit;
use crate::output::Format;
use crate::render::{markdown, sanitise, theme, time};

pub struct ForumDraft<'a> {
    pub category: &'a str,
    pub title: &'a str,
    pub body: Option<&'a str>,
    pub file: Option<&'a Path>,
}

#[derive(Default)]
pub struct ForumModeration {
    pub pinned: Option<bool>,
    pub locked: Option<bool>,
    pub hidden: Option<bool>,
}

const CATEGORIES: &[(&str, &str)] = &[
    ("anuncios", "Anuncios"),
    ("ayuda", "Ayuda"),
    ("ideas", "Ideas y peticiones"),
    ("proyectos", "Enseña tu proyecto"),
    ("general", "General"),
];

pub fn category_name(key: &str) -> &str {
    CATEGORIES
        .iter()
        .find(|(known, _)| *known == key)
        .map_or(key, |(_, name)| name)
}

pub fn replies_word(count: u32) -> String {
    match count {
        0 => "sin respuestas".to_owned(),
        1 => "1 respuesta".to_owned(),
        many => format!("{many} respuestas"),
    }
}

fn id_after<'a>(reference: &'a str, prefix: &str) -> Option<&'a str> {
    let start = reference.find(prefix)?;
    let rest = &reference[start..];
    let end = rest
        .char_indices()
        .skip(prefix.len())
        .find(|(_, c)| !c.is_ascii_alphanumeric())
        .map_or(rest.len(), |(at, _)| at);
    (end > prefix.len()).then(|| &rest[..end])
}

pub fn thread_id_in(reference: &str) -> String {
    id_after(reference, "thr_").map_or_else(|| reference.trim().to_owned(), str::to_owned)
}

pub fn post_id_in(reference: &str) -> String {
    id_after(reference, "rpl_")
        .or_else(|| id_after(reference, "thr_"))
        .map_or_else(|| reference.trim().to_owned(), str::to_owned)
}

pub fn moderation_body(change: &ForumModeration) -> Value {
    let mut body = Map::new();
    if let Some(pinned) = change.pinned {
        body.insert("pinned".into(), pinned.into());
    }
    if let Some(locked) = change.locked {
        body.insert("locked".into(), locked.into());
    }
    if let Some(hidden) = change.hidden {
        body.insert("hidden".into(), hidden.into());
    }
    Value::Object(body)
}

pub fn read_body(text: Option<&str>, file: Option<&Path>) -> Result<String> {
    if let Some(text) = text {
        return Ok(text.to_owned());
    }
    if let Some(path) = file {
        return std::fs::read_to_string(path)
            .with_context(|| format!("no se pudo leer {}", path.display()));
    }
    if std::io::stdin().is_terminal() {
        return Err(exit::Refused::invalid(
            "falta el mensaje: pásalo con --body, con --file o por la entrada estándar",
        )
        .into());
    }
    let mut read = String::new();
    std::io::stdin().read_to_string(&mut read)?;
    Ok(read)
}

fn author_words(author: &ForumAuthor) -> String {
    let name = sanitise::plain(&author.display_name);
    if author.team {
        format!("{name} {}", "· equipo".style(theme::accent()))
    } else {
        name
    }
}

fn badges(thread: &ForumThread) -> String {
    let mut words = Vec::new();
    if thread.pinned {
        words.push("fijada".style(theme::accent()).to_string());
    }
    if thread.solved {
        words.push(
            format!("{} resuelta", theme::CHECK)
                .style(theme::success())
                .to_string(),
        );
    }
    if thread.locked {
        words.push("cerrada".style(theme::muted()).to_string());
    }
    if thread.hidden {
        words.push("oculta".style(theme::warning()).to_string());
    }
    words.join("  ")
}

fn print_thread_line(thread: &ForumThread) {
    println!(
        "  {} {}  {}  {}",
        "▲".style(if thread.voted {
            theme::accent()
        } else {
            theme::muted()
        }),
        format!("{:>3}", thread.score).style(theme::strong()),
        sanitise::plain(&thread.title).style(theme::strong()),
        badges(thread),
    );
    println!(
        "         {}",
        format!(
            "{} · {} · {} · {} · {}",
            category_name(&thread.category),
            author_words(&thread.author),
            replies_word(thread.reply_count),
            time::when(&thread.last_activity_at),
            thread.id,
        )
        .style(theme::muted()),
    );
}

pub async fn list(client: &ApiClient, query: &ForumQuery<'_>, format: Format) -> Result<()> {
    let answer = client.forum_threads(query).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let page = &answer.body;
    if page.threads.is_empty() {
        println!(
            "  Aquí no hay conversaciones todavía. fundaia forum post --category ayuda --title … --body …"
        );
        return Ok(());
    }

    println!();
    for thread in &page.threads {
        print_thread_line(thread);
    }
    println!();
    let shown = if page.has_more {
        format!(
            "  página {} · {} conversaciones · la siguiente con --page {}",
            page.page.max(1),
            page.total,
            page.page.max(1) + 1
        )
    } else {
        format!("  {} conversaciones", page.total)
    };
    println!("{}", shown.style(theme::muted()));
    Ok(())
}

fn print_reply(reply: &ForumReply) {
    println!();
    let mut header = format!(
        "  {} {} · {} · ▲ {}",
        "──".style(theme::muted()),
        author_words(&reply.author).style(theme::strong()),
        time::when(&reply.created_at),
        reply.score,
    );
    if reply.edited_at.is_some() {
        header.push_str(" · editado");
    }
    if reply.accepted {
        header.push_str(&format!(
            "  {}",
            format!("{} la respuesta que lo resuelve", theme::CHECK).style(theme::success())
        ));
    }
    if reply.hidden {
        header.push_str(&format!("  {}", "oculta".style(theme::warning())));
    }
    println!("{header}");
    println!("  {}", reply.id.style(theme::muted()));
    println!("{}", markdown::body(&sanitise::plain(&reply.body)));
}

pub async fn show(client: &ApiClient, reference: &str, format: Format) -> Result<()> {
    let answer = client.forum_thread(&thread_id_in(reference)).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let view = &answer.body;
    let thread = &view.thread;
    println!();
    println!(
        "  {}  {}",
        sanitise::plain(&thread.title).style(theme::strong()),
        badges(thread)
    );
    println!(
        "  {}",
        format!(
            "{} · {} · {} · ▲ {} · {}",
            category_name(&thread.category),
            author_words(&thread.author),
            time::when(&thread.created_at),
            thread.score,
            replies_word(thread.reply_count),
        )
        .style(theme::muted())
    );
    println!(
        "  {}",
        client_address(client, &thread.path).style(theme::muted())
    );
    println!();
    println!(
        "{}",
        markdown::body(&sanitise::plain(thread.body.as_deref().unwrap_or("")))
    );
    for reply in &view.replies {
        print_reply(reply);
    }
    println!();
    Ok(())
}

fn client_address(client: &ApiClient, path: &str) -> String {
    format!("{}{path}", client.base().trim_end_matches('/'))
}

pub async fn post(client: &ApiClient, draft: ForumDraft<'_>, format: Format) -> Result<()> {
    let body = read_body(draft.body, draft.file)?;
    let answer = client
        .open_forum_thread(&serde_json::json!({
            "category": draft.category,
            "title": draft.title,
            "body": body,
        }))
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let thread = &answer.body.thread;
    println!(
        "  {} {} en {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&thread.title).style(theme::strong()),
        category_name(&thread.category),
    );
    println!(
        "  {}",
        client_address(client, &thread.path).style(theme::muted())
    );
    Ok(())
}

pub async fn reply(
    client: &ApiClient,
    reference: &str,
    text: Option<&str>,
    file: Option<&Path>,
    format: Format,
) -> Result<()> {
    let body = read_body(text, file)?;
    let answer = client
        .reply_forum_thread(&thread_id_in(reference), &body)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let thread = &answer.body.thread;
    println!(
        "  {} respondido en {} · ahora {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&thread.title).style(theme::strong()),
        replies_word(thread.reply_count),
    );
    println!(
        "  {}",
        format!(
            "{}#respuesta-{}",
            client_address(client, &thread.path),
            answer.body.reply.id
        )
        .style(theme::muted())
    );
    Ok(())
}

pub async fn vote(client: &ApiClient, reference: &str, format: Format) -> Result<()> {
    let answer = client.vote_forum_post(&post_id_in(reference)).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let vote = &answer.body.vote;
    println!(
        "  {} {} · ▲ {}",
        theme::CHECK.style(theme::success()),
        if vote.voted {
            "votado"
        } else {
            "voto retirado"
        },
        vote.score,
    );
    Ok(())
}

pub async fn solve(
    client: &ApiClient,
    thread: &str,
    reply: Option<&str>,
    clear: bool,
    format: Format,
) -> Result<()> {
    let chosen = match (reply, clear) {
        (Some(reply), false) => Some(post_id_in(reply)),
        (None, true) => None,
        _ => {
            return Err(exit::Refused::invalid(
                "di qué respuesta lo resuelve (rpl_…), o pasa --clear para desmarcarla",
            )
            .into())
        }
    };
    let answer = client
        .accept_forum_answer(&thread_id_in(thread), chosen.as_deref())
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let thread = &answer.body.thread;
    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&thread.title).style(theme::strong()),
        if thread.solved {
            "queda resuelta"
        } else {
            "vuelve a estar sin resolver"
        },
    );
    Ok(())
}

pub async fn moderate(
    client: &ApiClient,
    thread: &str,
    change: &ForumModeration,
    format: Format,
) -> Result<()> {
    let body = moderation_body(change);
    if body.as_object().is_none_or(Map::is_empty) {
        return Err(exit::Refused::invalid(
            "nada que cambiar: usa --pin, --unpin, --lock, --unlock, --hide o --unhide",
        )
        .into());
    }

    let answer = client
        .moderate_forum_thread(&thread_id_in(thread), &body)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let thread = &answer.body.thread;
    let state = badges(thread);
    println!(
        "  {} {} {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&thread.title).style(theme::strong()),
        if state.is_empty() {
            "abierta y visible".style(theme::muted()).to_string()
        } else {
            state
        },
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::client::ForumQuery;

    #[test]
    fn it_should_find_the_thread_in_a_forum_address() {
        assert_eq!(
            thread_id_in("https://fundaia.com/foro/t/thr_0abc12/como-conecto"),
            "thr_0abc12"
        );
    }

    #[test]
    fn it_should_take_a_bare_thread_id_as_it_is() {
        assert_eq!(thread_id_in(" thr_9 "), "thr_9");
    }

    #[test]
    fn it_should_find_a_reply_in_an_address_with_its_anchor() {
        assert_eq!(post_id_in("/foro/t/thr_1/x#respuesta-rpl_7zz"), "rpl_7zz");
    }

    #[test]
    fn it_should_fall_back_to_the_thread_when_no_reply_is_named() {
        assert_eq!(post_id_in("/foro/t/thr_1/x"), "thr_1");
    }

    #[test]
    fn it_should_name_a_category_in_spanish() {
        assert_eq!(category_name("proyectos"), "Enseña tu proyecto");
    }

    #[test]
    fn it_should_leave_an_unknown_category_as_it_came() {
        assert_eq!(category_name("soporte"), "soporte");
    }

    #[test]
    fn it_should_say_one_reply_in_the_singular() {
        assert_eq!(replies_word(1), "1 respuesta");
    }

    #[test]
    fn it_should_send_only_the_moderation_asked_for() {
        let body = moderation_body(&ForumModeration {
            locked: Some(true),
            ..ForumModeration::default()
        });
        assert_eq!(body, serde_json::json!({ "locked": true }));
    }

    #[test]
    fn it_should_ask_for_every_filter_given() {
        let path = crate::api::client::forum_threads_path(&ForumQuery {
            category: Some("ayuda"),
            sort: Some("top"),
            search: Some("redis lento"),
            page: Some(2),
        });
        assert_eq!(
            path,
            "/api/infra/forum/threads?category=ayuda&sort=top&q=redis%20lento&page=2"
        );
    }

    #[test]
    fn it_should_read_the_body_given_inline() {
        assert_eq!(read_body(Some("Hola"), None).unwrap(), "Hola");
    }
}
