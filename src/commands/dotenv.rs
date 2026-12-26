use crate::api::models::VariableDraft;
use crate::exit::Refused;

pub fn variables_in(text: &str, secret: bool) -> Result<Vec<VariableDraft>, Refused> {
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let mut found: Vec<VariableDraft> = Vec::new();
    let mut at = 0;

    while let Some(line) = lines.get(at) {
        let opened_at = at;
        at += 1;
        let Some((key, first)) = assigned(line.trim()) else {
            continue;
        };

        let mut written = first.trim().to_owned();
        while is_open(&written) {
            let Some(next) = lines.get(at) else {
                return Err(Refused::invalid(format!(
                    "la comilla que abre el valor de `{key}` en la línea {} no se cierra",
                    opened_at + 1
                )));
            };
            written.push('\n');
            written.push_str(next);
            at += 1;
        }

        let value = value_in(&written);
        match found.iter_mut().find(|one| one.key == key) {
            Some(earlier) => earlier.value = value,
            None => found.push(VariableDraft {
                key: key.to_owned(),
                value,
                secret,
            }),
        }
    }

    Ok(found)
}

fn assigned(line: &str) -> Option<(&str, &str)> {
    let exported = line
        .strip_prefix("export")
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .map(str::trim_start);
    let (key, value) = exported.unwrap_or(line).split_once('=')?;
    let key = key.trim_end();
    is_a_key(key).then_some((key, value))
}

fn is_a_key(key: &str) -> bool {
    !key.is_empty()
        && !key.starts_with(|c: char| c.is_ascii_digit())
        && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_open(written: &str) -> bool {
    written.starts_with(['"', '\'']) && quoted(written).is_none()
}

fn value_in(written: &str) -> String {
    match quoted(written) {
        Some(inner) if written.starts_with('"') => inner.replace("\\n", "\n").replace("\\\"", "\""),
        Some(inner) => inner.to_owned(),
        None => without_comment(written).trim_end().to_owned(),
    }
}

fn quoted(written: &str) -> Option<&str> {
    if let Some(rest) = written.strip_prefix('\'') {
        return rest.split_once('\'').map(|(inner, _)| inner);
    }
    let rest = written.strip_prefix('"')?;
    let mut escaped = false;
    let end = rest.find(|letter: char| {
        let closes = letter == '"' && !escaped;
        escaped = letter == '\\' && !escaped;
        closes
    })?;
    rest.get(..end)
}

fn without_comment(written: &str) -> &str {
    written
        .match_indices('#')
        .filter_map(|(at, _)| written.get(..at))
        .find(|before| before.ends_with(char::is_whitespace))
        .unwrap_or(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<VariableDraft> {
        variables_in(text, false).expect("every quote in the text is closed")
    }

    fn only(text: &str) -> VariableDraft {
        read(text)
            .pop()
            .expect("the text holds exactly one variable")
    }

    #[test]
    fn it_should_read_a_plain_assignment() {
        assert_eq!(only("PORT=8080").key, "PORT");
    }

    #[test]
    fn it_should_read_the_value_of_a_plain_assignment() {
        assert_eq!(only("PORT=8080").value, "8080");
    }

    #[test]
    fn it_should_tolerate_the_export_people_write_in_front() {
        assert_eq!(only("export PORT=8080").key, "PORT");
    }

    #[test]
    fn it_should_keep_every_equals_sign_after_the_first() {
        assert_eq!(
            only("DATABASE_URL=postgres://u:p@host/db?a=b").value,
            "postgres://u:p@host/db?a=b",
        );
    }

    #[test]
    fn it_should_take_off_double_quotes() {
        assert_eq!(only(r#"GREETING="hola mundo""#).value, "hola mundo");
    }

    #[test]
    fn it_should_take_off_single_quotes() {
        assert_eq!(only("GREETING='hola mundo'").value, "hola mundo");
    }

    #[test]
    fn it_should_keep_a_hash_that_is_inside_quotes() {
        assert_eq!(only(r#"PASSWORD="a#b""#).value, "a#b");
    }

    #[test]
    fn it_should_drop_a_trailing_comment_from_an_unquoted_value() {
        assert_eq!(only("PORT=8080 # the http one").value, "8080");
    }

    #[test]
    fn it_should_drop_a_trailing_comment_after_a_quoted_value() {
        assert_eq!(only(r#"PASSWORD="a#b" # the old one"#).value, "a#b");
    }

    #[test]
    fn it_should_skip_a_commented_line() {
        assert!(read("# PORT=8080").is_empty());
    }

    #[test]
    fn it_should_skip_a_blank_line() {
        assert!(read("\n   \n").is_empty());
    }

    #[test]
    fn it_should_skip_a_line_that_is_not_an_assignment() {
        assert!(read("just some prose").is_empty());
    }

    #[test]
    fn it_should_refuse_a_key_a_shell_would_not_export() {
        assert!(read("not-a-key=1").is_empty());
    }

    #[test]
    fn it_should_refuse_a_key_that_starts_with_a_digit() {
        assert!(read("1PORT=8080").is_empty());
    }

    #[test]
    fn it_should_read_every_variable_in_a_file() {
        assert_eq!(read("A=1\n\n# comment\nB=2\n").len(), 2);
    }

    #[test]
    fn it_should_mark_them_all_secret_when_asked_to() {
        assert!(variables_in("TOKEN=abc", true).expect("no quote is open")[0].secret);
    }

    #[test]
    fn it_should_leave_them_plain_when_not_asked_to() {
        assert!(!read("PORT=8080")[0].secret);
    }

    #[test]
    fn it_should_leave_a_platform_reference_exactly_as_written() {
        assert_eq!(
            only("DATABASE_URL=${{ Postgres.DATABASE_URL }}").value,
            "${{ Postgres.DATABASE_URL }}",
        );
    }

    #[test]
    fn it_should_read_a_double_quoted_value_that_spans_several_lines() {
        assert_eq!(
            only("KEY=\"-----BEGIN KEY-----\r\nAAAA\r\n-----END KEY-----\"\r\n").value,
            "-----BEGIN KEY-----\nAAAA\n-----END KEY-----",
        );
    }

    #[test]
    fn it_should_read_a_single_quoted_value_that_spans_several_lines() {
        assert_eq!(only("KEY='one\ntwo'").value, "one\ntwo");
    }

    #[test]
    fn it_should_not_mistake_a_line_inside_a_quoted_value_for_a_variable() {
        assert_eq!(read("KEY=\"one\nAAAA=\ntwo\"\nPORT=8080").len(), 2);
    }

    #[test]
    fn it_should_read_an_escaped_newline_in_a_double_quoted_value() {
        assert_eq!(only(r#"KEY="a\nb""#).value, "a\nb");
    }

    #[test]
    fn it_should_leave_an_escape_alone_in_a_single_quoted_value() {
        assert_eq!(only(r"KEY='a\nb'").value, r"a\nb");
    }

    #[test]
    fn it_should_keep_an_escaped_quote_inside_a_double_quoted_value() {
        assert_eq!(
            only(r#"CONFIG="{\"region\":\"eu\"}""#).value,
            r#"{"region":"eu"}"#
        );
    }

    #[test]
    fn it_should_let_the_last_assignment_of_a_key_win() {
        assert_eq!(only("PORT=8080\nPORT=9090").value, "9090");
    }

    #[test]
    fn it_should_say_where_a_quote_that_never_closes_was_opened() {
        assert_eq!(
            variables_in("PORT=8080\nKEY=\"hunter2\nA=1", false)
                .err()
                .map(|refused| refused.to_string()),
            Some("la comilla que abre el valor de `KEY` en la línea 2 no se cierra".to_owned()),
        );
    }
}
