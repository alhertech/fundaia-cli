use std::time::Duration;

use crate::api::models::database_updates::{
    CurrentVersion, Estimate, PhaseStatus, UpdateKind, UpgradeKind, UpgradePhase, UpgradeStatus,
};
use crate::commands::read::human_size;
use crate::render::sanitise;

pub fn approximately(seconds: u64) -> String {
    if seconds <= 1 {
        return "1 s".to_owned();
    }
    if seconds < 10 {
        return format!("unos {seconds} s");
    }
    if seconds <= 55 {
        let rounded = seconds.div_ceil(5) * 5;
        return format!("unos {rounded} s");
    }
    if seconds < 3_600 {
        let minutes = ((seconds + 30) / 60).max(1);
        if minutes == 1 {
            return "1 min".to_owned();
        }
        return format!("unos {minutes} min");
    }
    let hours = (seconds + 1_800) / 3_600;
    if hours == 1 {
        "1 h".to_owned()
    } else {
        format!("unas {hours} h")
    }
}

pub fn estimate_sentence(estimate: &Estimate) -> String {
    let total = capitalised(&approximately(estimate.total_seconds));
    if estimate.downtime_seconds == 0 {
        return format!("{total} en total, sin pausar ninguna consulta.");
    }
    format!(
        "{total} en total; las consultas esperan {}, sin cortar ninguna conexión.",
        approximately(estimate.downtime_seconds)
    )
}

pub fn disk_warning(estimate: &Estimate) -> Option<String> {
    (estimate.fits == Some(false)).then(|| {
        format!(
            "No cabe en el disco del servidor, porque hacen falta {} libres y quedan {}.",
            human_size(estimate.required_free_bytes),
            human_size(estimate.free_bytes.unwrap_or(0)),
        )
    })
}

pub fn remaining_seconds(phases: &[UpgradePhase], running_for: Duration) -> u64 {
    phases
        .iter()
        .map(|phase| match phase.status {
            PhaseStatus::Pending => phase.estimated_seconds,
            PhaseStatus::Running => phase
                .estimated_seconds
                .saturating_sub(running_for.as_secs()),
            _ => 0,
        })
        .sum()
}

pub fn version_of(current: &CurrentVersion) -> String {
    current
        .version
        .as_deref()
        .map_or_else(|| current.major.to_string(), sanitise::plain)
}

pub fn kind_word(kind: UpdateKind) -> &'static str {
    match kind {
        UpdateKind::Minor => "menor",
        UpdateKind::Major => "mayor",
    }
}

pub fn upgrade_kind_word(kind: UpgradeKind) -> &'static str {
    match kind {
        UpgradeKind::Minor => "menor",
        UpgradeKind::Major => "mayor",
        UpgradeKind::Pooler => "pooler",
        UpgradeKind::Unknown => "desconocida",
    }
}

pub fn status_word(status: UpgradeStatus) -> &'static str {
    match status {
        UpgradeStatus::Running => "en curso",
        UpgradeStatus::Succeeded => "terminada",
        UpgradeStatus::Failed => "falló",
        UpgradeStatus::RollingBack => "volviendo atrás",
        UpgradeStatus::RolledBack => "vuelta atrás",
        UpgradeStatus::Unknown => "desconocido",
    }
}

fn capitalised(text: &str) -> String {
    let mut characters = text.chars();
    characters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(characters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::database_updates::{Consumer, EstimateBasis};

    fn estimate(total: u64, downtime: u64, consumers: &[&str]) -> Estimate {
        Estimate {
            total_seconds: total,
            downtime_seconds: downtime,
            data_bytes: 471_859_200,
            basis: EstimateBasis::Default,
            consumers: consumers
                .iter()
                .map(|name| Consumer {
                    service_environment_id: format!("sve_{name}"),
                    name: (*name).to_owned(),
                })
                .collect(),
            required_free_bytes: 1_179_648_000,
            free_bytes: Some(399_431_958_528),
            fits: Some(true),
        }
    }

    #[test]
    fn it_should_not_warn_about_disk_when_the_free_space_could_not_be_measured() {
        let unmeasured = Estimate {
            free_bytes: None,
            fits: None,
            ..estimate(45, 2, &[])
        };
        assert_eq!(disk_warning(&unmeasured), None);
    }

    #[test]
    fn it_should_read_an_estimate_whose_free_space_is_unknown() {
        let read: Estimate = serde_json::from_str(
            r#"{"totalSeconds":45,"downtimeSeconds":2,"dataBytes":0,"basis":"default","consumers":[],"requiredFreeBytes":0,"freeBytes":null,"fits":null}"#,
        )
        .expect("an estimate with nulls");
        assert_eq!(read.fits, None);
    }

    fn phase(status: PhaseStatus, estimated_seconds: u64) -> UpgradePhase {
        UpgradePhase {
            key: "phase-1".to_owned(),
            label: "Fase 1".to_owned(),
            status,
            estimated_seconds,
            started_at: None,
            finished_at: None,
        }
    }

    #[test]
    fn it_should_say_how_long_queries_wait_and_that_no_connection_is_cut() {
        assert_eq!(
            estimate_sentence(&estimate(140, 3, &["web", "api"])),
            "Unos 2 min en total; las consultas esperan unos 3 s, sin cortar ninguna conexión."
        );
    }

    #[test]
    fn it_should_say_an_upgrade_without_a_pause_pauses_nothing() {
        assert_eq!(
            estimate_sentence(&estimate(20, 0, &[])),
            "Unos 20 s en total, sin pausar ninguna consulta."
        );
    }

    #[test]
    fn it_should_round_a_long_upgrade_to_hours() {
        assert_eq!(approximately(2 * 3_600 + 600), "unas 2 h");
    }

    #[test]
    fn it_should_not_say_about_one_minute() {
        assert_eq!(approximately(75), "1 min");
    }

    #[test]
    fn it_should_say_a_minute_rather_than_sixty_seconds() {
        assert_eq!(approximately(57), "1 min");
    }

    #[test]
    fn it_should_never_promise_less_than_a_second() {
        assert_eq!(approximately(0), "1 s");
    }

    #[test]
    fn it_should_warn_when_the_copy_does_not_fit_on_the_disk() {
        let mut tight = estimate(140, 120, &["web"]);
        tight.fits = Some(false);
        tight.free_bytes = Some(400 * 1024 * 1024);
        assert_eq!(
            disk_warning(&tight).unwrap(),
            "No cabe en el disco del servidor, porque hacen falta 1,1 GB libres y quedan 400,0 MB."
        );
    }

    #[test]
    fn it_should_not_warn_when_the_copy_fits() {
        assert!(disk_warning(&estimate(140, 120, &["web"])).is_none());
    }

    #[test]
    fn it_should_count_what_is_left_of_the_running_phase_and_all_that_waits() {
        let phases = [
            phase(PhaseStatus::Done, 5),
            phase(PhaseStatus::Running, 40),
            phase(PhaseStatus::Pending, 30),
        ];
        assert_eq!(remaining_seconds(&phases, Duration::from_secs(15)), 55);
    }

    #[test]
    fn it_should_not_count_below_zero_when_a_phase_overruns() {
        let phases = [
            phase(PhaseStatus::Running, 10),
            phase(PhaseStatus::Pending, 30),
        ];
        assert_eq!(remaining_seconds(&phases, Duration::from_secs(25)), 30);
    }

    #[test]
    fn it_should_fall_back_to_the_major_when_the_exact_version_is_unmeasured() {
        let current = CurrentVersion {
            major: 16,
            version: None,
        };
        assert_eq!(version_of(&current), "16");
    }
}
