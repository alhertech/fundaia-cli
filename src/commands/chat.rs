use anyhow::Result;
use owo_colors::{OwoColorize, Style};
use serde_json::{Map, Value};

use crate::api::client::{ApiClient, ChatPageQuery};
use crate::api::models::{ChatChannel, ChatMessage, ChatReaction, TeamPerson};
use crate::commands::forum::replies_word;
use crate::commands::team::{counted, person_name, project_for, text_of};
use crate::exit::Refused;
use crate::output::Format;
use crate::render::table::{Cell, Table};
use crate::render::{markdown, sanitise, theme, time};

pub mod cli;

const DEFAULT_CHANNEL: &str = "general";

pub struct ReadRequest<'a> {
    pub project: Option<&'a str>,
    pub channel: Option<&'a str>,
    pub before: Option<&'a str>,
    pub limit: Option<u32>,
    pub thread: Option<&'a str>,
    pub mark_read: bool,
}

pub struct Outgoing<'a> {
    pub project: Option<&'a str>,
    pub channel: Option<&'a str>,
    pub thread: Option<&'a str>,
    pub words: &'a [String],
}

pub struct ChannelDraft<'a> {
    pub name: &'a str,
    pub topic: Option<&'a str>,
    pub announces: Option<&'a str>,
}

#[derive(Default)]
pub struct ChannelChange<'a> {
    pub name: Option<&'a str>,
    pub topic: Option<&'a str>,
    pub announces: Option<&'a str>,
    pub archived: Option<bool>,
}

pub fn channel_named(reference: &str) -> String {
    reference.trim().trim_start_matches('#').to_owned()
}

pub fn message_id_in(reference: &str) -> String {
    let trimmed = reference.trim();
    let Some(start) = trimmed.find("msg_") else {
        return trimmed.to_owned();
    };
    trimmed[start..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

fn is_id_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_' || character == '-'
}

pub fn mentions_drawn(body: &str, people: &[TeamPerson]) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("<@") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let id_length = after
            .char_indices()
            .find(|(_, c)| !is_id_character(*c))
            .map_or(after.len(), |(at, _)| at);
        if id_length > 0 && after[id_length..].starts_with('>') {
            let id = &after[..id_length];
            let name = people
                .iter()
                .find(|person| person.id == id)
                .map_or(id, person_name);
            out.push('@');
            out.push_str(name);
            rest = &after[id_length + 1..];
        } else {
            out.push_str("<@");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn handle_of(person: &TeamPerson) -> Vec<String> {
    let mut handles = Vec::new();
    if let Some(login) = &person.github_login {
        handles.push(login.to_lowercase());
    }
    if !person.display_name.contains(char::is_whitespace) && !person.display_name.is_empty() {
        handles.push(person.display_name.to_lowercase());
    }
    handles
}

pub fn mentions_written(text: &str, members: &[TeamPerson]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('@') {
        let before = &rest[..start];
        out.push_str(before);
        let after = &rest[start + 1..];
        let handle_length = after
            .char_indices()
            .find(|(_, c)| !(is_id_character(*c) || *c == '.'))
            .map_or(after.len(), |(at, _)| at);
        let handle = after[..handle_length].trim_end_matches('.');
        let glued = before.chars().last().is_some_and(is_id_character);
        let member = (!glued && !handle.is_empty())
            .then(|| {
                let wanted = handle.to_lowercase();
                members
                    .iter()
                    .find(|person| handle_of(person).contains(&wanted))
            })
            .flatten();
        match member {
            Some(person) => {
                out.push_str(&format!("<@{}>", person.id));
                rest = &after[handle.len()..];
            }
            None => {
                out.push('@');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn reactions_line(reactions: &[ChatReaction]) -> String {
    reactions
        .iter()
        .filter(|reaction| reaction.count > 0)
        .map(|reaction| {
            let count = reaction.count.to_string();
            let count = if reaction.mine {
                count.style(theme::accent()).to_string()
            } else {
                count.style(theme::muted()).to_string()
            };
            format!("{} {count}", sanitise::plain(&reaction.emoji))
        })
        .collect::<Vec<_>>()
        .join("  ")
}

fn tone_style(tone: &str) -> Style {
    match tone {
        "success" => theme::success(),
        "danger" => theme::danger(),
        "warning" => theme::warning(),
        _ => theme::info(),
    }
}

fn indented(text: &str, indent: &str) -> Vec<String> {
    text.lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect()
}

pub fn message_block(message: &ChatMessage, people: &[TeamPerson], indent: &str) -> Vec<String> {
    let author = message.author.as_ref().map_or_else(
        || "Fundaia".to_owned(),
        |person| sanitise::plain(person_name(person)),
    );
    let mut meta = vec![time::when(&message.created_at)];
    if message.edited_at.is_some() && !message.deleted {
        meta.push("editado".to_owned());
    }
    if message.pinned {
        meta.push("fijado".to_owned());
    }
    meta.push(message.id.clone());

    let mut lines = vec![format!(
        "{indent}{}  {}",
        author.style(theme::strong()),
        meta.join(", ").style(theme::muted()),
    )];

    if message.deleted {
        lines.push(format!(
            "{indent}  {}",
            "mensaje borrado".style(theme::muted())
        ));
    } else if let Some(event) = message.event.as_ref().filter(|_| message.author.is_none()) {
        let title = if event.title.is_empty() {
            &message.body
        } else {
            &event.title
        };
        lines.push(format!(
            "{indent}  {} {}",
            "●".style(tone_style(&event.tone)),
            sanitise::plain(title),
        ));
        if let Some(detail) = event.detail.as_deref().filter(|detail| !detail.is_empty()) {
            lines.extend(indented(
                &sanitise::plain(detail).style(theme::muted()).to_string(),
                &format!("{indent}    "),
            ));
        }
    } else {
        let body = markdown::body(&sanitise::plain(&mentions_drawn(&message.body, people)));
        lines.extend(indented(&body, indent));
    }

    let mut footer = Vec::new();
    let reactions = reactions_line(&message.reactions);
    if !reactions.is_empty() {
        footer.push(reactions);
    }
    if message.reply_count > 0 {
        footer.push(
            format!(
                "{} (fundaia chat read --thread {})",
                replies_word(message.reply_count),
                message.id
            )
            .style(theme::accent())
            .to_string(),
        );
    }
    if !footer.is_empty() {
        lines.push(format!("{indent}  {}", footer.join(", ")));
    }
    lines
}

fn print_block(lines: &[String]) {
    for line in lines {
        println!("{line}");
    }
}

pub fn unread_words(unread: u32, mentions: u32) -> String {
    let mut words = Vec::new();
    if unread > 0 {
        words.push(format!("{unread} sin leer"));
    }
    if mentions > 0 {
        words.push(counted(mentions, "mención", "menciones"));
    }
    if words.is_empty() {
        "al día".to_owned()
    } else {
        words.join(", ")
    }
}

pub fn announces_word(announces: &str) -> &str {
    match announces {
        "all" => "todo",
        "failures" => "fallos",
        "none" => "nada",
        other => other,
    }
}

pub fn channel_change_body(change: &ChannelChange<'_>) -> Value {
    let mut body = Map::new();
    if let Some(name) = change.name {
        body.insert("name".into(), channel_named(name).into());
    }
    if let Some(topic) = change.topic {
        body.insert("topic".into(), topic.into());
    }
    if let Some(announces) = change.announces {
        body.insert("announces".into(), announces.into());
    }
    if let Some(archived) = change.archived {
        body.insert("archived".into(), archived.into());
    }
    Value::Object(body)
}

pub async fn inbox(client: &ApiClient, format: Format) -> Result<()> {
    let answer = client.chat_inbox().await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let inbox = &answer.body;
    println!();
    println!(
        "  {}",
        unread_words(inbox.unread, inbox.mentions).style(theme::strong())
    );
    if inbox.projects.is_empty() {
        println!(
            "  {}",
            "Ningún proyecto tuyo tiene chat todavía.".style(theme::muted())
        );
    }
    for project in &inbox.projects {
        println!();
        println!(
            "  {}  {}",
            sanitise::plain(&project.name).style(theme::strong()),
            unread_words(project.unread, project.mentions).style(theme::muted()),
        );
        for channel in &project.channels {
            let words = unread_words(channel.unread, channel.mentions);
            let style = if channel.mentions > 0 {
                theme::accent()
            } else if channel.unread > 0 {
                theme::strong()
            } else {
                theme::muted()
            };
            println!(
                "    {:<24} {}",
                format!("#{}", sanitise::plain(&channel.name)),
                words.style(style),
            );
        }
    }
    if !inbox.recent_mentions.is_empty() {
        println!();
        println!("  {}", "Te mencionaron".style(theme::strong()));
        for message in &inbox.recent_mentions {
            println!();
            println!(
                "    {}",
                format!(
                    "{}, #{}",
                    sanitise::plain(message.project_name.as_deref().unwrap_or("")),
                    sanitise::plain(message.channel_name.as_deref().unwrap_or("")),
                )
                .style(theme::muted())
            );
            print_block(&message_block(message, &inbox.people, "    "));
        }
    }
    println!();
    Ok(())
}

fn channel_row(channel: &ChatChannel) -> Vec<Cell> {
    vec![
        Cell::styled(format!("#{}", channel.name), theme::strong()),
        Cell::plain(announces_word(&channel.announces)),
        Cell::plain(unread_words(channel.unread, channel.mentions)),
        Cell::styled(channel.topic.clone().unwrap_or_default(), theme::muted()),
    ]
}

pub async fn channels(client: &ApiClient, project: Option<&str>, format: Format) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client.chat_overview(&project.id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let overview = &answer.body;
    println!();
    let mut table = Table::new(&["canal", "avisa de", "", "tema"]);
    for channel in &overview.channels {
        table.push(channel_row(channel));
    }
    table.print_or("  Este proyecto no tiene canales todavía.");
    if !overview.archived.is_empty() {
        println!();
        println!("  {}", "Archivados".style(theme::muted()));
        let mut archived = Table::new(&["canal", "avisa de", "", "tema"]);
        for channel in &overview.archived {
            archived.push(channel_row(channel));
        }
        archived.print();
    }
    if !overview.members.is_empty() {
        let names: Vec<String> = overview
            .members
            .iter()
            .map(|person| match &person.github_login {
                Some(login) if login != person_name(person) => {
                    format!("{} (@{login})", sanitise::plain(person_name(person)))
                }
                _ => format!("@{}", sanitise::plain(person_name(person))),
            })
            .collect();
        println!();
        println!(
            "  {} {}",
            "En el equipo están".style(theme::muted()),
            names.join(", ")
        );
    }
    println!();
    Ok(())
}

pub async fn read(client: &ApiClient, request: &ReadRequest<'_>, format: Format) -> Result<()> {
    let project = project_for(client, request.project).await?;
    if let Some(thread) = request.thread {
        return read_thread(client, &project.id, &message_id_in(thread), request, format).await;
    }

    let channel = channel_named(request.channel.unwrap_or(DEFAULT_CHANNEL));
    let answer = client
        .chat_messages(
            &project.id,
            &channel,
            &ChatPageQuery {
                before: request.before.map(message_id_in).as_deref(),
                limit: request.limit,
            },
        )
        .await?;
    if request.mark_read {
        let last = answer
            .body
            .messages
            .last()
            .map(|message| message.id.as_str());
        client.mark_chat_read(&project.id, &channel, last).await?;
    }
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let page = &answer.body;
    println!();
    println!(
        "  {}  {}",
        format!("#{}", sanitise::plain(&page.channel.name)).style(theme::strong()),
        sanitise::plain(page.channel.topic.as_deref().unwrap_or("")).style(theme::muted()),
    );
    if page.messages.is_empty() {
        println!();
        println!(
            "  {}",
            "Nadie ha escrito aquí todavía. fundaia chat send … lo estrena.".style(theme::muted())
        );
    }
    let mut divided = false;
    for message in &page.messages {
        println!();
        if !divided && message.seq > page.last_read_seq && page.last_read_seq > 0 {
            println!("  {}", "── Nuevos ──".style(theme::accent()));
            divided = true;
        }
        print_block(&message_block(message, &page.people, "  "));
    }
    println!();
    let mut notes = Vec::new();
    if page.has_more {
        if let Some(first) = page.messages.first() {
            notes.push(format!(
                "más antiguos con fundaia chat read {} --before {}",
                page.channel.name, first.id
            ));
        }
    }
    if page.pinned_count > 0 {
        notes.push(counted(page.pinned_count, "fijado", "fijados"));
    }
    if request.mark_read {
        notes.push("marcado como leído".to_owned());
    }
    if !notes.is_empty() {
        println!("  {}", notes.join(", ").style(theme::muted()));
    }
    Ok(())
}

async fn read_thread(
    client: &ApiClient,
    project_id: &str,
    message_id: &str,
    request: &ReadRequest<'_>,
    format: Format,
) -> Result<()> {
    let answer = client.chat_thread(project_id, message_id).await?;
    if request.mark_read {
        let channel = &answer.body.channel.id;
        let last = answer
            .body
            .replies
            .last()
            .map_or(answer.body.root.id.as_str(), |reply| reply.id.as_str());
        client
            .mark_chat_read(project_id, channel, Some(last))
            .await?;
    }
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let thread = &answer.body;
    println!();
    println!(
        "  {}",
        format!("Hilo en #{}", sanitise::plain(&thread.channel.name)).style(theme::muted())
    );
    println!();
    print_block(&message_block(&thread.root, &thread.people, "  "));
    for reply in &thread.replies {
        println!();
        print_block(&message_block(reply, &thread.people, "      "));
    }
    println!();
    println!(
        "  {}",
        format!(
            "responde con fundaia chat send --thread {} …",
            thread.root.id
        )
        .style(theme::muted())
    );
    Ok(())
}

pub async fn send(client: &ApiClient, outgoing: &Outgoing<'_>, format: Format) -> Result<()> {
    let typed = text_of(outgoing.words)?;
    let project = project_for(client, outgoing.project).await?;
    let thread = outgoing.thread.map(message_id_in);
    let (overview, channel) = match (outgoing.channel, thread.as_deref()) {
        (Some(channel), _) => (
            client.chat_overview(&project.id).await?,
            channel_named(channel),
        ),
        (None, Some(root)) => {
            let (overview, thread) = tokio::join!(
                client.chat_overview(&project.id),
                client.chat_thread(&project.id, root)
            );
            (overview?, thread?.body.channel.id)
        }
        (None, None) => (
            client.chat_overview(&project.id).await?,
            DEFAULT_CHANNEL.to_owned(),
        ),
    };
    let body = mentions_written(&typed, &overview.body.members);
    let answer = client
        .post_chat_message(&project.id, &channel, &body, thread.as_deref())
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let channel_name = overview
        .body
        .channels
        .iter()
        .find(|known| known.id == channel || known.name == channel)
        .map_or(channel.as_str(), |known| known.name.as_str());
    let place = if thread.is_some() {
        format!("en el hilo de #{}", sanitise::plain(channel_name))
    } else {
        format!("en #{}", sanitise::plain(channel_name))
    };
    println!(
        "  {} enviado {place} ({})",
        theme::CHECK.style(theme::success()),
        answer.body.message.id.style(theme::muted()),
    );
    Ok(())
}

fn print_changed(verb: &str, message: &ChatMessage) {
    println!(
        "  {} {verb} ({})",
        theme::CHECK.style(theme::success()),
        message.id.style(theme::muted()),
    );
}

pub async fn edit(
    client: &ApiClient,
    project: Option<&str>,
    message: &str,
    words: &[String],
    format: Format,
) -> Result<()> {
    let typed = text_of(words)?;
    let project = project_for(client, project).await?;
    let members = client.chat_overview(&project.id).await?.body.members;
    let answer = client
        .change_chat_message(
            &project.id,
            &message_id_in(message),
            &serde_json::json!({ "body": mentions_written(&typed, &members) }),
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_changed("editado", &answer.body.message);
    Ok(())
}

pub fn deletion_refusal(message_id: &str, confirmation: Option<&str>) -> Option<String> {
    let typed = confirmation.map(message_id_in);
    (typed.as_deref() != Some(message_id)).then(|| {
        format!(
            "borrar un mensaje no se deshace (queda \"mensaje borrado\" en su sitio). Repite su id con --confirm {message_id}"
        )
    })
}

pub async fn delete(
    client: &ApiClient,
    project: Option<&str>,
    message: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    let message_id = message_id_in(message);
    if let Some(refusal) = deletion_refusal(&message_id, confirmation) {
        return Err(Refused::invalid(refusal).into());
    }
    let project = project_for(client, project).await?;
    let answer = client.delete_chat_message(&project.id, &message_id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_changed("borrado", &answer.body.message);
    Ok(())
}

pub async fn react(
    client: &ApiClient,
    project: Option<&str>,
    message: &str,
    emoji: &str,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client
        .react_to_chat_message(&project.id, &message_id_in(message), emoji.trim())
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let message = &answer.body.message;
    let mine = message
        .reactions
        .iter()
        .any(|reaction| reaction.emoji == emoji.trim() && reaction.mine);
    println!(
        "  {} {} {} ({})",
        theme::CHECK.style(theme::success()),
        emoji.trim(),
        if mine { "puesta" } else { "quitada" },
        message.id.style(theme::muted()),
    );
    let reactions = reactions_line(&message.reactions);
    if !reactions.is_empty() {
        println!("  {reactions}");
    }
    Ok(())
}

pub async fn pin(
    client: &ApiClient,
    project: Option<&str>,
    message: &str,
    unpin: bool,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let answer = client
        .change_chat_message(
            &project.id,
            &message_id_in(message),
            &serde_json::json!({ "pinned": !unpin }),
        )
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_changed(
        if answer.body.message.pinned {
            "fijado"
        } else {
            "ya no está fijado"
        },
        &answer.body.message,
    );
    Ok(())
}

pub async fn search(
    client: &ApiClient,
    project: Option<&str>,
    words: &[String],
    format: Format,
) -> Result<()> {
    let wanted = words.join(" ");
    if wanted.trim().is_empty() {
        return Err(Refused::invalid("di qué buscar").into());
    }
    let project = project_for(client, project).await?;
    let answer = client.search_chat(&project.id, wanted.trim()).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let found = &answer.body;
    if found.results.is_empty() {
        println!(
            "  Nada en el chat de {} dice \"{}\".",
            project.name,
            sanitise::plain(wanted.trim())
        );
        return Ok(());
    }
    for hit in &found.results {
        println!();
        println!(
            "  {}",
            format!("#{}", sanitise::plain(&hit.channel.name)).style(theme::muted())
        );
        print_block(&message_block(&hit.message, &found.people, "  "));
    }
    println!();
    println!(
        "  {}",
        counted(
            u32::try_from(found.results.len()).unwrap_or(u32::MAX),
            "mensaje",
            "mensajes"
        )
        .style(theme::muted())
    );
    Ok(())
}

fn print_channel(client: &ApiClient, verb: &str, channel: &ChatChannel) {
    println!(
        "  {} #{} {verb}, avisa de {}",
        theme::CHECK.style(theme::success()),
        sanitise::plain(&channel.name).style(theme::strong()),
        announces_word(&channel.announces),
    );
    println!("  {}", client.address(&channel.path).style(theme::muted()));
}

pub async fn add_channel(
    client: &ApiClient,
    project: Option<&str>,
    draft: &ChannelDraft<'_>,
    format: Format,
) -> Result<()> {
    let project = project_for(client, project).await?;
    let mut fields = Map::new();
    fields.insert("name".into(), channel_named(draft.name).into());
    if let Some(topic) = draft.topic {
        fields.insert("topic".into(), topic.into());
    }
    if let Some(announces) = draft.announces {
        fields.insert("announces".into(), announces.into());
    }
    let answer = client
        .create_chat_channel(&project.id, &Value::Object(fields))
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_channel(client, "creado", &answer.body.channel);
    Ok(())
}

pub async fn edit_channel(
    client: &ApiClient,
    project: Option<&str>,
    channel: &str,
    change: &ChannelChange<'_>,
    format: Format,
) -> Result<()> {
    let body = channel_change_body(change);
    if body.as_object().is_none_or(Map::is_empty) {
        return Err(Refused::invalid(
            "nada que cambiar. Usa --name, --topic, --announces, --archive o --restore",
        )
        .into());
    }
    let project = project_for(client, project).await?;
    let answer = client
        .change_chat_channel(&project.id, &channel_named(channel), &body)
        .await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let channel = &answer.body.channel;
    print_channel(
        client,
        if channel.archived {
            "archivado"
        } else {
            "cambiado"
        },
        channel,
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::{ChatInbox, ChatOverview, ChatPage, ChatThread};

    const PAGE: &str = r#"{
        "channel": { "id": "chn_1", "name": "general", "topic": "Todo el equipo", "isDefault": true,
            "announces": "all", "createdAt": "2026-07-30T10:00:00.000Z", "lastMessageAt": null,
            "archived": false, "archivedAt": null, "unread": 0, "mentions": 0, "path": "/p/prj_1/chat/chn_1" },
        "messages": [
            { "id": "msg_1", "seq": 1, "channelId": "chn_1", "kind": "text", "body": "Hola <@usr_1>, mira T-1",
              "author": { "id": "usr_1", "displayName": "Ana", "githubLogin": "ana-garcia", "avatarUrl": null },
              "event": null, "threadRootId": null, "replyCount": 1, "lastReplyAt": "2026-07-30T10:00:00.000Z",
              "pinned": false, "pinnedAt": null, "pinnedBy": null, "editedAt": null, "deleted": false,
              "createdAt": "2026-07-30T10:00:00.000Z",
              "reactions": [ { "emoji": "🚀", "count": 2, "mine": true, "userIds": ["usr_1", "usr_2"] } ],
              "can": { "edit": true, "delete": true } },
            { "id": "msg_3", "seq": 3, "channelId": "chn_1", "kind": "event", "body": "Nueva tarea T-1 \"Login con passkeys\"",
              "author": null,
              "event": { "type": "card-created", "tone": "info", "title": "Nueva tarea T-1 \"Login con passkeys\"",
                  "detail": null, "path": "/p/prj_1/tablero/T-1", "serviceName": null, "serviceEnvironmentId": null,
                  "deploymentId": null, "deploymentNumber": null, "environment": null, "cardNumber": 1, "actorId": "usr_1" },
              "threadRootId": null, "replyCount": 0, "lastReplyAt": null, "pinned": false, "pinnedAt": null,
              "pinnedBy": null, "editedAt": null, "deleted": false, "createdAt": "2026-07-30T10:00:00.000Z",
              "reactions": [], "can": { "edit": false, "delete": true } }
        ],
        "hasMore": false, "lastReadSeq": 2, "pinnedCount": 0,
        "people": [ { "id": "usr_1", "displayName": "Ana", "githubLogin": "ana-garcia", "avatarUrl": null } ],
        "cards": [ { "id": "crd_1", "number": 1, "reference": "T-1", "title": "Login con passkeys",
            "column": "doing", "priority": "high", "archived": false, "path": "/p/prj_1/tablero/T-1" } ]
    }"#;

    const THREAD: &str = r#"{
        "channel": { "id": "chn_1", "name": "general" },
        "root": { "id": "msg_1", "seq": 1, "body": "Hola", "author": null, "replyCount": 1 },
        "replies": [ { "id": "msg_2", "seq": 2, "body": "Respuesta", "threadRootId": "msg_1",
            "author": { "id": "usr_1", "displayName": "Ana" } } ],
        "people": [], "cards": []
    }"#;

    const INBOX: &str = r#"{
        "unread": 0, "mentions": 0,
        "projects": [ { "id": "prj_1", "name": "Tienda", "unread": 0, "mentions": 0,
            "lastMessageAt": "2026-07-30T10:00:00.000Z",
            "channels": [ { "id": "chn_1", "name": "general", "topic": null, "announces": "all" },
                          { "id": "chn_2", "name": "frontend-web", "topic": "La web", "announces": "failures" } ] } ],
        "recentMentions": [], "people": []
    }"#;

    const OVERVIEW: &str = r#"{
        "projectId": "prj_1", "channels": [], "archived": [],
        "members": [ { "id": "usr_1", "displayName": "usr_1", "githubLogin": "usr_1", "avatarUrl": null } ],
        "unread": 0, "mentions": 0, "reactions": ["👍", "🚀"], "announcements": ["all", "failures", "none"],
        "viewer": { "userId": "usr_1", "isOwner": true }, "somethingNew": { "added": "later" }
    }"#;

    fn page() -> ChatPage {
        serde_json::from_str(PAGE).expect("the page the server sends parses")
    }

    fn ana() -> Vec<TeamPerson> {
        vec![TeamPerson {
            id: "usr_1".to_owned(),
            display_name: "Ana".to_owned(),
            github_login: Some("ana-garcia".to_owned()),
            avatar_url: None,
        }]
    }

    #[test]
    fn it_should_draw_a_mention_with_the_name_of_whoever_it_names() {
        assert_eq!(
            mentions_drawn("Hola <@usr_1>, mira", &ana()),
            "Hola @Ana, mira"
        );
    }

    #[test]
    fn it_should_draw_a_mention_of_someone_unknown_by_their_id() {
        assert_eq!(
            mentions_drawn("<@usr_9> ¿lo ves?", &ana()),
            "@usr_9 ¿lo ves?"
        );
    }

    #[test]
    fn it_should_leave_an_unclosed_mention_as_it_was_written() {
        assert_eq!(mentions_drawn("a <@usr_1 b", &ana()), "a <@usr_1 b");
    }

    #[test]
    fn it_should_write_a_mention_by_github_login_as_the_person_s_id() {
        assert_eq!(
            mentions_written("@ana-garcia mira esto", &ana()),
            "<@usr_1> mira esto"
        );
    }

    #[test]
    fn it_should_write_a_mention_by_name_ignoring_case() {
        assert_eq!(
            mentions_written("gracias @ana.", &ana()),
            "gracias <@usr_1>."
        );
    }

    #[test]
    fn it_should_leave_an_email_address_alone() {
        assert_eq!(
            mentions_written("escribe a hola@ana", &ana()),
            "escribe a hola@ana"
        );
    }

    #[test]
    fn it_should_leave_todos_for_the_server_to_notify_everyone() {
        assert_eq!(mentions_written("@todos atentos", &ana()), "@todos atentos");
    }

    #[test]
    fn it_should_find_the_message_in_a_web_address() {
        assert_eq!(
            message_id_in("https://x.fundaia.com/p/prj_1/chat/chn_1?m=msg_0abc12#x"),
            "msg_0abc12"
        );
    }

    #[test]
    fn it_should_take_a_channel_with_its_hash() {
        assert_eq!(channel_named("#deploys"), "deploys");
    }

    #[test]
    fn it_should_draw_a_reaction_as_its_emoji_and_count() {
        let drawn = theme::silenced(|| reactions_line(&page().messages[0].reactions));
        assert_eq!(drawn, "🚀 2");
    }

    #[test]
    fn it_should_sign_an_event_as_fundaia() {
        let block = theme::silenced(|| message_block(&page().messages[1], &[], "  "));
        assert!(block[0].starts_with("  Fundaia"));
    }

    #[test]
    fn it_should_show_the_event_s_title_as_its_text() {
        let block = theme::silenced(|| message_block(&page().messages[1], &[], "  "));
        assert_eq!(block[1], "    ● Nueva tarea T-1 \"Login con passkeys\"");
    }

    #[test]
    fn it_should_draw_the_mentions_of_a_message_it_shows() {
        let page = page();
        let block = theme::silenced(|| message_block(&page.messages[0], &page.people, "  "));
        assert_eq!(block[1], "    Hola @Ana, mira T-1");
    }

    #[test]
    fn it_should_point_at_the_thread_of_a_message_with_replies() {
        let block = theme::silenced(|| message_block(&page().messages[0], &[], "  "));
        assert!(block[2].ends_with("1 respuesta (fundaia chat read --thread msg_1)"));
    }

    #[test]
    fn it_should_join_the_reactions_and_the_replies_with_a_comma() {
        let block = theme::silenced(|| message_block(&page().messages[0], &[], "  "));
        assert_eq!(
            block[2],
            "    🚀 2, 1 respuesta (fundaia chat read --thread msg_1)"
        );
    }

    #[test]
    fn it_should_say_a_deleted_message_was_deleted() {
        let mut message = page().messages.remove(0);
        message.deleted = true;
        let block = theme::silenced(|| message_block(&message, &[], "  "));
        assert_eq!(block[1], "    mensaje borrado");
    }

    #[test]
    fn it_should_decode_a_page_of_messages() {
        assert_eq!(page().last_read_seq, 2);
    }

    #[test]
    fn it_should_decode_the_cards_a_page_names() {
        assert_eq!(page().cards[0].reference, "T-1");
    }

    #[test]
    fn it_should_decode_a_thread_with_fields_left_out() {
        let thread: ChatThread = serde_json::from_str(THREAD).unwrap();
        assert_eq!(thread.replies[0].thread_root_id.as_deref(), Some("msg_1"));
    }

    #[test]
    fn it_should_decode_an_inbox_whose_topic_is_null() {
        let inbox: ChatInbox = serde_json::from_str(INBOX).unwrap();
        assert_eq!(inbox.projects[0].channels.len(), 2);
    }

    #[test]
    fn it_should_decode_an_overview_with_fields_it_does_not_know() {
        let overview: ChatOverview = serde_json::from_str(OVERVIEW).unwrap();
        assert_eq!(overview.announcements, ["all", "failures", "none"]);
    }

    #[test]
    fn it_should_say_a_channel_with_nothing_new_is_up_to_date() {
        assert_eq!(unread_words(0, 0), "al día");
    }

    #[test]
    fn it_should_say_how_many_are_unread_and_how_many_mention_you() {
        assert_eq!(unread_words(4, 1), "4 sin leer, 1 mención");
    }

    #[test]
    fn it_should_send_only_the_channel_changes_asked_for() {
        let body = channel_change_body(&ChannelChange {
            announces: Some("failures"),
            archived: Some(true),
            ..ChannelChange::default()
        });
        assert_eq!(
            body,
            serde_json::json!({ "announces": "failures", "archived": true })
        );
    }

    #[test]
    fn it_should_refuse_a_deletion_not_confirmed_with_the_message_s_id() {
        assert!(deletion_refusal("msg_1", Some("yes")).is_some());
    }

    #[test]
    fn it_should_delete_a_message_confirmed_with_its_id() {
        assert_eq!(deletion_refusal("msg_1", Some("msg_1")), None);
    }

    #[test]
    fn it_should_ask_for_older_messages_before_one() {
        let path = crate::api::client::chat_messages_path(
            "prj_1",
            "general",
            &ChatPageQuery {
                before: Some("msg_9"),
                limit: Some(20),
            },
        );
        assert_eq!(
            path,
            "/api/infra/projects/prj%5F1/chat/channels/general/messages?before=msg%5F9&limit=20"
        );
    }
}
