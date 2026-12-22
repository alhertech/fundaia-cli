use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformChangelog {
    pub releases: Vec<PlatformRelease>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformRelease {
    pub version: String,
    pub date: Option<String>,
    pub anchor: String,
    pub headline: String,
    pub sections: Vec<PlatformSection>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformSection {
    pub title: Option<String>,
    pub paragraphs: Vec<String>,
    pub entries: Vec<PlatformEntry>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformEntry {
    pub title: Option<String>,
    pub text: String,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlatformChangelogSummary {
    pub releases: Vec<ReleaseBrief>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReleaseBrief {
    pub version: String,
    pub date: Option<String>,
    pub anchor: String,
    pub headline: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReleaseHeading<'a> {
    pub version: &'a str,
    pub date: Option<&'a str>,
}

pub fn release_heading(line: &str) -> Option<ReleaseHeading<'_>> {
    let rest = line.trim_end().strip_prefix("## ")?;
    let rest = rest.strip_prefix('v').unwrap_or(rest);
    let (version, tail) = match rest.find(char::is_whitespace) {
        Some(at) => rest.split_at(at),
        None => (rest, ""),
    };
    if !is_version(version) {
        return None;
    }

    let tail = without_dash(tail.trim_start());
    if tail.is_empty() {
        return Some(ReleaseHeading {
            version,
            date: None,
        });
    }
    is_iso_date(tail).then_some(ReleaseHeading {
        version,
        date: Some(tail),
    })
}

fn without_dash(tail: &str) -> &str {
    tail.strip_prefix(['—', '–', '-'])
        .filter(|rest| rest.starts_with(char::is_whitespace))
        .map_or(tail, str::trim_start)
}

fn is_version(text: &str) -> bool {
    let (core, suffix) = match text.find(['-', '+']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    };
    let numbers: Vec<&str> = core.split('.').collect();
    numbers.len() == 3
        && numbers.iter().all(|number| is_digits(number))
        && suffix.is_none_or(|suffix| {
            !suffix.is_empty()
                && suffix
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        })
}

fn is_iso_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    matches!(parts.as_slice(), [year, month, day]
        if year.len() == 4 && month.len() == 2 && day.len() == 2)
        && parts.iter().all(|part| is_digits(part))
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date_of(line: &str) -> Option<&str> {
        release_heading(line).and_then(|heading| heading.date)
    }

    #[test]
    fn it_should_read_the_version_without_its_v() {
        assert_eq!(
            release_heading("## v1.2.3 2026-12-12").map(|heading| heading.version),
            Some("1.2.3")
        );
    }

    #[test]
    fn it_should_read_a_heading_written_without_the_v() {
        assert!(release_heading("## 1.2.3").is_some());
    }

    #[test]
    fn it_should_read_a_date_after_a_dash() {
        assert_eq!(date_of("## v1.2.3 — 2026-12-12"), Some("2026-12-12"));
    }

    #[test]
    fn it_should_read_a_date_without_a_dash() {
        assert_eq!(date_of("## v1.2.3 2026-12-12  "), Some("2026-12-12"));
    }

    #[test]
    fn it_should_keep_a_prerelease_in_the_version() {
        assert_eq!(
            release_heading("## v1.2.3-rc.1").map(|heading| heading.version),
            Some("1.2.3-rc.1")
        );
    }

    #[test]
    fn it_should_refuse_the_unreleased_section() {
        assert_eq!(release_heading("## Unreleased"), None);
    }

    #[test]
    fn it_should_refuse_a_heading_followed_by_something_that_is_not_a_date() {
        assert_eq!(release_heading("## v1.2.3 pronto"), None);
    }

    #[test]
    fn it_should_refuse_a_version_with_an_empty_suffix() {
        assert_eq!(release_heading("## v1.2.3-"), None);
    }
}
