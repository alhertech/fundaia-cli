use std::io::{IsTerminal, Read, Write};
use std::path::Path;

use anyhow::{Context, Result};
use owo_colors::{OwoColorize, Style};
use serde_json::{Map, Value};

use crate::api::models::email::EmailAttachment;
use crate::commands::upload::human_size;
use crate::exit::Refused;
use crate::output::{self, Format};
use crate::render::{sanitise, theme};

pub fn pair_of(given: &str, what: &str) -> Result<(String, String)> {
    let Some((key, value)) = given.split_once('=') else {
        return Err(Refused::invalid(format!(
            "`{given}` no es {what}. Escríbelo como CLAVE=VALOR"
        ))
        .into());
    };
    let key = key.trim();
    if key.is_empty() {
        return Err(Refused::invalid(format!("`{given}` no dice el nombre de {what}")).into());
    }
    Ok((key.to_owned(), value.to_owned()))
}

pub fn object_of(given: &[String], what: &str) -> Result<Map<String, Value>> {
    let mut object = Map::new();
    for entry in given {
        let (key, value) = pair_of(entry, what)?;
        object.insert(key, value.into());
    }
    Ok(object)
}

pub fn text_from(inline: Option<&str>, file: Option<&Path>) -> Result<Option<String>> {
    if let Some(text) = inline {
        return Ok(Some(text.to_owned()));
    }
    let Some(path) = file else {
        return Ok(None);
    };
    if path == Path::new("-") {
        if std::io::stdin().is_terminal() {
            return Err(Refused::invalid(
                "`-` lee la entrada estándar, y nadie está escribiendo en ella",
            )
            .into());
        }
        let mut read = String::new();
        std::io::stdin().read_to_string(&mut read)?;
        return Ok(Some(read));
    }
    std::fs::read_to_string(path)
        .map(Some)
        .with_context(|| format!("no se pudo leer {}", path.display()))
}

pub fn insert_text(body: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(value) = value {
        body.insert(key.into(), value.into());
    }
}

pub fn insert_list(body: &mut Map<String, Value>, key: &str, values: &[String]) {
    if !values.is_empty() {
        body.insert(key.into(), values.into());
    }
}

pub fn one_named<T>(
    items: Vec<T>,
    reference: &str,
    keys: impl Fn(&T) -> Vec<String>,
    what: &str,
) -> Result<T> {
    let wanted = reference.trim().to_lowercase();
    let mut matched: Vec<T> = items
        .into_iter()
        .filter(|item| keys(item).iter().any(|key| key.to_lowercase() == wanted))
        .collect();
    match matched.len() {
        0 => Err(Refused::not_found(format!("`{reference}` no es {what} de este proyecto")).into()),
        1 => Ok(matched.remove(0)),
        many => Err(Refused::invalid(format!(
            "`{reference}` nombra a {many} a la vez, así que usa el id"
        ))
        .into()),
    }
}

pub fn confirmed(typed: Option<&str>, accepted: &[&str], refusal: String) -> Result<()> {
    let given = typed.map(str::trim).unwrap_or_default();
    if !given.is_empty() && accepted.iter().any(|one| one.eq_ignore_ascii_case(given)) {
        Ok(())
    } else {
        Err(Refused::invalid(refusal).into())
    }
}

pub fn attachment_named(
    attachments: Vec<EmailAttachment>,
    reference: &str,
) -> Result<EmailAttachment> {
    if let Ok(position) = reference.trim().parse::<u32>() {
        return attachments
            .into_iter()
            .find(|one| one.position == position)
            .ok_or_else(|| {
                Refused::not_found(format!("este correo no tiene el adjunto {position}")).into()
            });
    }
    one_named(
        attachments,
        reference,
        |one| vec![one.filename.clone()],
        "un adjunto",
    )
}

pub fn save_file(
    bytes: &[u8],
    into: Option<&Path>,
    described: Map<String, Value>,
    format: Format,
) -> Result<()> {
    let Some(path) = into else {
        return write_out(bytes);
    };
    std::fs::write(path, bytes)
        .with_context(|| format!("no se pudo escribir {}", path.display()))?;
    if format.is_json() {
        let mut answer = described;
        answer.insert("file".into(), path.display().to_string().into());
        answer.insert("bytes".into(), bytes.len().into());
        output::emit(&answer);
        return Ok(());
    }
    done(&format!(
        "{} {}",
        path.display().style(theme::strong()),
        format!("({})", human_size(bytes.len() as u64)).style(theme::muted())
    ));
    Ok(())
}

fn write_out(bytes: &[u8]) -> Result<()> {
    let mut out = std::io::stdout().lock();
    if out.is_terminal() {
        out.write_all(sanitise::plain(&String::from_utf8_lossy(bytes)).as_bytes())?;
    } else {
        out.write_all(bytes)?;
    }
    out.flush()?;
    Ok(())
}

pub fn removed(format: Format, id: &str, sentence: String) {
    if format.is_json() {
        output::emit(&serde_json::json!({ "removed": id }));
        return;
    }
    done(&sentence);
}

pub fn done(sentence: &str) {
    println!("  {} {sentence}", theme::CHECK.style(theme::success()));
}

pub fn hint(text: &str) {
    println!("  {}", text.style(theme::muted()));
}

pub fn body_lines(text: &str) -> Vec<String> {
    sanitise::plain(text)
        .lines()
        .map(|line| {
            if line.trim().is_empty() {
                String::new()
            } else {
                format!("  {line}")
            }
        })
        .collect()
}

pub fn print_body(text: &str) {
    for line in body_lines(text) {
        println!("{line}");
    }
    println!();
}

pub fn switch_of(given: Option<&str>) -> Option<bool> {
    given.map(|word| word == "on")
}

pub fn yes_no(on: bool) -> &'static str {
    if on {
        "sí"
    } else {
        "no"
    }
}

pub fn addresses(list: &[String]) -> String {
    sanitise::plain(&list.join(", "))
}

pub fn status_word(status: &str) -> &str {
    match status {
        "queued" => "en cola",
        "scheduled" => "programado",
        "sending" => "enviando",
        "sent" => "enviado",
        "delivered" => "entregado",
        "delivery_delayed" => "retrasado",
        "bounced" => "rebotado",
        "complained" => "queja",
        "failed" => "falló",
        "canceled" => "cancelado",
        "suppressed" => "suprimido",
        "opened" => "abierto",
        "clicked" => "clic",
        "unsubscribed" => "baja",
        other => other,
    }
}

pub fn status_style(status: &str) -> Style {
    match status {
        "delivered" | "sent" | "verified" | "opened" | "clicked" => theme::success(),
        "bounced" | "complained" | "failed" | "mismatch" | "suppressed" => theme::danger(),
        "queued" | "scheduled" | "sending" | "delivery_delayed" | "pending" | "not_started"
        | "temporary_failure" => theme::warning(),
        _ => theme::muted(),
    }
}

pub fn euros(cents: u64) -> String {
    if cents.is_multiple_of(100) {
        format!("{} €", cents / 100)
    } else {
        format!("{},{:02} €", cents / 100, cents % 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_split_a_pair_at_its_first_equals_sign() {
        assert_eq!(
            pair_of("X-Entity-Ref-ID=a=b", "una cabecera").unwrap(),
            ("X-Entity-Ref-ID".to_owned(), "a=b".to_owned())
        );
    }

    #[test]
    fn it_should_refuse_a_pair_without_an_equals_sign() {
        assert!(pair_of("categoria", "una etiqueta").is_err());
    }

    #[test]
    fn it_should_refuse_a_pair_without_a_name() {
        assert!(pair_of("=valor", "una variable").is_err());
    }

    #[test]
    fn it_should_find_a_thing_by_its_name_whatever_its_case() {
        let found = one_named(
            vec![("aud_1", "Clientes"), ("aud_2", "Prensa")],
            "clientes",
            |(id, name)| vec![(*id).to_owned(), (*name).to_owned()],
            "una audiencia",
        )
        .unwrap();
        assert_eq!(found.0, "aud_1");
    }

    #[test]
    fn it_should_refuse_a_name_that_two_things_share() {
        let refused = one_named(
            vec![("aud_1", "Clientes"), ("aud_2", "clientes")],
            "Clientes",
            |(id, name)| vec![(*id).to_owned(), (*name).to_owned()],
            "una audiencia",
        )
        .unwrap_err();
        assert_eq!(crate::exit::classify(&refused).code(), 4);
    }

    #[test]
    fn it_should_exit_three_for_a_name_nobody_has() {
        let refused = one_named(
            vec![("aud_1", "Clientes")],
            "Prensa",
            |(id, name)| vec![(*id).to_owned(), (*name).to_owned()],
            "una audiencia",
        )
        .unwrap_err();
        assert_eq!(crate::exit::classify(&refused).code(), 3);
    }

    #[test]
    fn it_should_accept_a_confirmation_typed_in_another_case() {
        assert!(confirmed(Some("Tienda.com"), &["tienda.com"], String::new()).is_ok());
    }

    #[test]
    fn it_should_refuse_a_removal_without_its_confirmation() {
        assert!(confirmed(None, &["tienda.com"], String::new()).is_err());
    }

    #[test]
    fn it_should_leave_the_blank_lines_of_a_body_without_indentation() {
        assert_eq!(body_lines("Hola,\n\nAdiós"), ["  Hola,", "", "  Adiós"]);
    }

    #[test]
    fn it_should_say_whole_euros_without_cents() {
        assert_eq!(euros(1_500), "15 €");
    }

    #[test]
    fn it_should_say_cents_with_a_comma() {
        assert_eq!(euros(80), "0,80 €");
    }

    fn attachments() -> Vec<EmailAttachment> {
        serde_json::from_str(
            r#"[{ "position": 0, "filename": "factura.pdf" }, { "position": 1, "filename": "Foto.png" }]"#,
        )
        .unwrap()
    }

    #[test]
    fn it_should_find_an_attachment_by_its_position() {
        assert_eq!(
            attachment_named(attachments(), "1").unwrap().filename,
            "Foto.png"
        );
    }

    #[test]
    fn it_should_find_an_attachment_by_its_name_whatever_its_case() {
        assert_eq!(
            attachment_named(attachments(), "foto.png")
                .unwrap()
                .position,
            1
        );
    }

    #[test]
    fn it_should_exit_three_for_an_attachment_the_email_does_not_have() {
        let refused = attachment_named(attachments(), "7").unwrap_err();
        assert_eq!(crate::exit::classify(&refused).code(), 3);
    }

    #[test]
    fn it_should_name_a_delayed_delivery_in_spanish() {
        assert_eq!(status_word("delivery_delayed"), "retrasado");
    }
}
