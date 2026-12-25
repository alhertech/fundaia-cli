use std::time::{Duration, Instant};

use anyhow::Result;
use owo_colors::OwoColorize;

use super::wording::{restore_phase, stop_notice};
use crate::api::client::{Answer, ApiClient};
use crate::api::models::backups::{
    Backup, InPlaceRestore, Restore, RestoreAnswer, RestoreMode, RestoreStatus,
};
use crate::exit::{BackupRestoreFailed, Refused};
use crate::output::Format;
use crate::render::progress::ProgressLine;
use crate::render::time::{elapsed, format_millis};
use crate::render::{sanitise, theme};

pub const POLL_INTERVAL: Duration = Duration::from_secs(2);

pub struct RestoreOptions<'a> {
    pub backup_id: &'a str,
    pub confirmation: Option<&'a str>,
    pub new_environment: Option<&'a str>,
}

impl RestoreOptions<'_> {
    fn mode(&self) -> RestoreMode {
        if self.new_environment.is_some() {
            RestoreMode::NewEnvironment
        } else {
            RestoreMode::InPlace
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    NoDowntime,
    StopsService(Option<u64>),
    NewEnvironment,
}

pub fn admission(backup: &Backup, mode: RestoreMode) -> Result<Admission, Refused> {
    let restorable = backup.restorable.as_ref();
    if mode == RestoreMode::NewEnvironment {
        if restorable.is_some_and(|restorable| !restorable.new_environment) {
            return Err(Refused::invalid(format!(
                "{} no se puede restaurar en un entorno nuevo",
                backup.id
            )));
        }
        return Ok(Admission::NewEnvironment);
    }
    match restorable.map(|restorable| restorable.in_place) {
        Some(InPlaceRestore::Unavailable) => Err(Refused::invalid(format!(
            "{} ya no se puede restaurar porque falta el archivo en el servidor y en el remoto",
            backup.id
        ))),
        Some(InPlaceRestore::NoDowntime) => Ok(Admission::NoDowntime),
        _ => Ok(Admission::StopsService(backup.stop_seconds())),
    }
}

pub fn confirmed(subject: &str, confirmation: Option<&str>, why: &str) -> Result<(), Refused> {
    if confirmation == Some(subject) {
        return Ok(());
    }
    Err(Refused::invalid(format!(
        "escribe `--confirm {subject}` para seguir, porque {why}"
    )))
}

pub async fn restore(
    client: &ApiClient,
    request: RestoreOptions<'_>,
    format: Format,
) -> Result<()> {
    let mode = request.mode();
    let why = match mode {
        RestoreMode::NewEnvironment => {
            "se crea un entorno nuevo con los datos de la copia, sin tocar el original"
        }
        _ => "se sustituyen los datos actuales por los de la copia, después de guardar una copia de cómo están",
    };
    confirmed(request.backup_id, request.confirmation, why)?;

    let backup = client.backup(request.backup_id).await?.body.backup;
    let admitted = admission(&backup, mode)?;
    if !format.is_json() {
        print_admission(&backup, admitted, request.new_environment);
    }

    let started = client
        .restore_backup(request.backup_id, mode, request.new_environment)
        .await?;
    let finished = watch(client, started, format).await?;
    if !format.is_json() {
        print_outcome(&finished, request.new_environment);
    }
    settled(&finished)
}

pub async fn rollback(
    client: &ApiClient,
    restore_id: &str,
    confirmation: Option<&str>,
    format: Format,
) -> Result<()> {
    confirmed(
        restore_id,
        confirmation,
        "la base vuelve a la instancia de antes de restaurar y lo escrito desde entonces se pierde",
    )?;
    if !format.is_json() {
        println!();
        println!(
            "  {} Volviendo a como estaba antes de {}…",
            "↶".style(theme::warning()),
            restore_id.style(theme::strong()),
        );
        println!();
    }
    let started = client.rollback_restore(restore_id).await?;
    let finished = watch(client, started, format).await?;
    if !format.is_json() {
        print_outcome(&finished, None);
    }
    settled(&finished)
}

async fn watch(
    client: &ApiClient,
    started: Answer<RestoreAnswer>,
    format: Format,
) -> Result<Restore> {
    if format.is_json() {
        return follow(client, started, POLL_INTERVAL, &mut JsonLines::new(format)).await;
    }
    let mut view = PhaseView::new();
    let finished = follow(client, started, POLL_INTERVAL, &mut view).await;
    view.finish(finished.as_ref().ok());
    finished
}

fn print_admission(backup: &Backup, admitted: Admission, new_environment: Option<&str>) {
    println!();
    match admitted {
        Admission::NoDowntime => println!(
            "  {} Restaurando {} encima de la base, sin cortar el servicio, aunque las consultas esperan unos segundos mientras cambia.",
            theme::ARROW.style(theme::accent()),
            backup.id.style(theme::strong()),
        ),
        Admission::StopsService(seconds) => {
            println!(
                "  {} Restaurando {} encima del volumen.",
                theme::ARROW.style(theme::accent()),
                backup.id.style(theme::strong()),
            );
            println!("  {}", stop_notice(seconds).style(theme::warning()));
        }
        Admission::NewEnvironment => println!(
            "  {} Restaurando {} en el entorno nuevo {}; el original no se toca.",
            theme::ARROW.style(theme::accent()),
            backup.id.style(theme::strong()),
            sanitise::plain(new_environment.unwrap_or_default()).style(theme::strong()),
        ),
    }
    println!();
}

fn print_outcome(restore: &Restore, new_environment: Option<&str>) {
    let took = elapsed(&restore.started_at, restore.finished_at.as_deref());
    match restore.status {
        RestoreStatus::Succeeded => {
            match new_environment {
                Some(name) => println!(
                    "  {} Datos de {} en el entorno {} en {took}.",
                    theme::CHECK.style(theme::success()),
                    restore.backup_id.style(theme::strong()),
                    sanitise::plain(name).style(theme::strong()),
                ),
                None => println!(
                    "  {} Restaurada desde {} en {took}. Antes se guardó una copia de cómo estaba.",
                    theme::CHECK.style(theme::success()),
                    restore.backup_id.style(theme::strong()),
                ),
            }
            if restore.can_rollback {
                println!(
                    "  {}",
                    format!(
                        "Para volver a como estaba en las próximas 24 h, usa `fundaia backups rollback {0} --confirm {0}`",
                        restore.id
                    )
                    .style(theme::muted())
                );
            }
        }
        RestoreStatus::RolledBack => println!(
            "  {} De vuelta a como estaba antes de {} en {took}.",
            theme::CHECK.style(theme::success()),
            restore.id.style(theme::strong()),
        ),
        _ => return,
    }
    println!();
}

fn settled(restore: &Restore) -> Result<()> {
    if matches!(
        restore.status,
        RestoreStatus::Succeeded | RestoreStatus::RolledBack
    ) {
        return Ok(());
    }
    Err(BackupRestoreFailed(restore.error.as_deref().map_or_else(
        || format!("la restauración {} no terminó bien", restore.id),
        sanitise::plain,
    ))
    .into())
}

pub trait RestoreSource {
    async fn restore(&self, restore_id: &str) -> Result<Answer<RestoreAnswer>>;
}

impl RestoreSource for ApiClient {
    async fn restore(&self, restore_id: &str) -> Result<Answer<RestoreAnswer>> {
        self.backup_restore(restore_id).await
    }
}

pub trait RestoreObserver {
    fn seen(&mut self, answer: &Answer<RestoreAnswer>);
}

pub async fn follow(
    source: &impl RestoreSource,
    started: Answer<RestoreAnswer>,
    interval: Duration,
    observer: &mut impl RestoreObserver,
) -> Result<Restore> {
    let mut current = started;
    loop {
        observer.seen(&current);
        if !current.body.restore.status.in_flight() {
            return Ok(current.body.restore);
        }
        tokio::time::sleep(interval).await;
        current = source.restore(&current.body.restore.id).await?;
    }
}

type Signature = (RestoreStatus, Option<String>);

fn signature(restore: &Restore) -> Signature {
    (restore.status, restore.phase.clone())
}

#[derive(Default)]
pub struct ChangeDetector {
    last: Option<Signature>,
}

impl ChangeDetector {
    pub fn changed(&mut self, restore: &Restore) -> bool {
        let now = signature(restore);
        if self.last.as_ref() == Some(&now) {
            return false;
        }
        self.last = Some(now);
        true
    }
}

pub struct JsonLines {
    changes: ChangeDetector,
    format: Format,
}

impl JsonLines {
    pub fn new(format: Format) -> Self {
        Self {
            changes: ChangeDetector::default(),
            format,
        }
    }
}

impl RestoreObserver for JsonLines {
    fn seen(&mut self, answer: &Answer<RestoreAnswer>) {
        if self.changes.changed(&answer.body.restore) {
            self.format.emit(&answer.raw);
        }
    }
}

pub fn finished_phase_line(phase: &str, took_millis: Option<i64>, failed: bool) -> String {
    let (glyph, style) = if failed {
        (theme::CROSS, theme::danger())
    } else {
        (theme::CHECK, theme::success())
    };
    let took = took_millis.map_or_else(String::new, format_millis);
    format!(
        "  {} {}  {}",
        glyph.style(style),
        restore_phase(phase),
        took.style(theme::muted()),
    )
}

pub fn running_phase_line(phase: &str, running_millis: Option<i64>) -> String {
    let running = running_millis.map_or_else(
        || "…".to_owned(),
        |millis| format!(", lleva {}", format_millis(millis)),
    );
    format!(
        "  {} {}{running}",
        "●".style(theme::accent()),
        restore_phase(phase)
    )
}

struct PhaseView {
    progress: ProgressLine,
    current: Option<(String, Instant)>,
}

impl PhaseView {
    fn new() -> Self {
        Self {
            progress: ProgressLine::new(false),
            current: None,
        }
    }

    fn close_current(&mut self, failed: bool) {
        if let Some((phase, since)) = self.current.take() {
            self.progress.clear();
            let took = i64::try_from(since.elapsed().as_millis()).ok();
            println!("{}", finished_phase_line(&phase, took, failed));
        }
    }

    fn finish(&mut self, finished: Option<&Restore>) {
        let failed = finished.is_none_or(|restore| {
            !matches!(
                restore.status,
                RestoreStatus::Succeeded | RestoreStatus::RolledBack
            )
        });
        self.close_current(failed);
        self.progress.clear();
    }
}

impl RestoreObserver for PhaseView {
    fn seen(&mut self, answer: &Answer<RestoreAnswer>) {
        let restore = &answer.body.restore;
        let Some(phase) = restore.phase.as_deref().filter(|phase| *phase != "done") else {
            return;
        };
        let moved_on = self
            .current
            .as_ref()
            .is_none_or(|(current, _)| current != phase);
        if moved_on {
            self.close_current(false);
            self.current = Some((phase.to_owned(), Instant::now()));
        }
        if !restore.status.in_flight() {
            return;
        }
        if self.progress.is_interactive() {
            let running = self.current.as_ref().map_or(0, |(_, since)| {
                i64::try_from(since.elapsed().as_millis()).unwrap_or(i64::MAX)
            });
            self.progress
                .draw(&running_phase_line(phase, Some(running)));
        } else if moved_on {
            println!("{}", running_phase_line(phase, None));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;
    use crate::api::models::backups::Restorable;

    fn backup(restorable: Option<Restorable>, stop_seconds: Option<u64>) -> Backup {
        let mut backup = serde_json::from_value::<Backup>(serde_json::json!({
            "id": "bkp_1",
            "status": "ready",
            "createdAt": "2026-11-16T10:00:00.000Z",
        }))
        .unwrap();
        backup.restorable = restorable;
        backup.estimated_stop_seconds = stop_seconds;
        backup
    }

    fn restorable(in_place: InPlaceRestore, new_environment: bool) -> Option<Restorable> {
        Some(Restorable {
            in_place,
            new_environment,
            estimated_seconds: None,
        })
    }

    fn restore(status: RestoreStatus, phase: Option<&str>) -> Restore {
        Restore {
            id: "rst_1".to_owned(),
            backup_id: "bkp_1".to_owned(),
            mode: RestoreMode::InPlace,
            status,
            phase: phase.map(str::to_owned),
            started_at: "2026-11-16T10:00:00.000Z".to_owned(),
            finished_at: None,
            error: None,
            can_rollback: false,
        }
    }

    fn answered(restore: Restore) -> Answer<RestoreAnswer> {
        Answer {
            raw: serde_json::Value::Null,
            body: RestoreAnswer { restore },
        }
    }

    struct Scripted {
        answers: RefCell<VecDeque<Restore>>,
        asked: RefCell<usize>,
    }

    impl Scripted {
        fn new(answers: Vec<Restore>) -> Self {
            Self {
                answers: RefCell::new(answers.into()),
                asked: RefCell::new(0),
            }
        }
    }

    impl RestoreSource for Scripted {
        async fn restore(&self, _restore_id: &str) -> Result<Answer<RestoreAnswer>> {
            *self.asked.borrow_mut() += 1;
            let next = self
                .answers
                .borrow_mut()
                .pop_front()
                .ok_or_else(|| anyhow::anyhow!("asked once too often"))?;
            Ok(answered(next))
        }
    }

    #[derive(Default)]
    struct Recorded {
        phases: Vec<Option<String>>,
    }

    impl RestoreObserver for Recorded {
        fn seen(&mut self, answer: &Answer<RestoreAnswer>) {
            self.phases.push(answer.body.restore.phase.clone());
        }
    }

    fn in_place_run() -> Vec<Restore> {
        vec![
            restore(RestoreStatus::Running, Some("new-instance")),
            restore(RestoreStatus::Running, Some("switching")),
            restore(RestoreStatus::Succeeded, Some("done")),
        ]
    }

    #[test]
    fn it_should_restore_a_postgres_dump_without_stopping_the_service() {
        let backup = backup(restorable(InPlaceRestore::NoDowntime, true), None);
        assert_eq!(
            admission(&backup, RestoreMode::InPlace).unwrap(),
            Admission::NoDowntime
        );
    }

    #[test]
    fn it_should_carry_the_estimated_stop_of_a_volume_restore() {
        let backup = backup(restorable(InPlaceRestore::StopsService, true), Some(45));
        assert_eq!(
            admission(&backup, RestoreMode::InPlace).unwrap(),
            Admission::StopsService(Some(45))
        );
    }

    #[test]
    fn it_should_read_the_estimate_inside_restorable_when_the_server_puts_it_there() {
        let mut backup = backup(restorable(InPlaceRestore::StopsService, true), None);
        if let Some(restorable) = backup.restorable.as_mut() {
            restorable.estimated_seconds = Some(30);
        }
        assert_eq!(
            admission(&backup, RestoreMode::InPlace).unwrap(),
            Admission::StopsService(Some(30))
        );
    }

    #[test]
    fn it_should_assume_the_service_stops_when_the_server_does_not_say() {
        let backup = backup(None, None);
        assert_eq!(
            admission(&backup, RestoreMode::InPlace).unwrap(),
            Admission::StopsService(None)
        );
    }

    #[test]
    fn it_should_refuse_a_copy_whose_archive_is_gone() {
        let backup = backup(restorable(InPlaceRestore::Unavailable, false), None);
        assert!(admission(&backup, RestoreMode::InPlace).is_err());
    }

    #[test]
    fn it_should_refuse_a_new_environment_the_server_rules_out() {
        let backup = backup(restorable(InPlaceRestore::StopsService, false), None);
        assert!(admission(&backup, RestoreMode::NewEnvironment).is_err());
    }

    #[test]
    fn it_should_not_warn_about_a_stop_when_restoring_into_a_new_environment() {
        let backup = backup(restorable(InPlaceRestore::StopsService, true), Some(45));
        assert_eq!(
            admission(&backup, RestoreMode::NewEnvironment).unwrap(),
            Admission::NewEnvironment
        );
    }

    #[test]
    fn it_should_refuse_a_restore_confirmed_with_another_name() {
        assert!(confirmed("bkp_1", Some("production"), "motivo").is_err());
    }

    #[test]
    fn it_should_accept_a_restore_confirmed_with_its_own_id() {
        assert!(confirmed("bkp_1", Some("bkp_1"), "motivo").is_ok());
    }

    #[tokio::test]
    async fn it_should_follow_a_restore_until_it_is_done() {
        let source = Scripted::new(in_place_run());
        let started = answered(restore(RestoreStatus::Running, Some("safety-copy")));
        let finished = follow(&source, started, Duration::ZERO, &mut Recorded::default())
            .await
            .unwrap();
        assert_eq!(finished.status, RestoreStatus::Succeeded);
    }

    #[tokio::test]
    async fn it_should_show_every_phase_it_reads_to_the_observer() {
        let source = Scripted::new(in_place_run());
        let started = answered(restore(RestoreStatus::Running, Some("safety-copy")));
        let mut recorded = Recorded::default();
        follow(&source, started, Duration::ZERO, &mut recorded)
            .await
            .unwrap();
        assert_eq!(
            recorded.phases,
            vec![
                Some("safety-copy".to_owned()),
                Some("new-instance".to_owned()),
                Some("switching".to_owned()),
                Some("done".to_owned()),
            ]
        );
    }

    #[tokio::test]
    async fn it_should_stop_asking_once_the_restore_failed() {
        let source = Scripted::new(vec![
            restore(RestoreStatus::Failed, Some("loading")),
            restore(RestoreStatus::Running, Some("switching")),
        ]);
        let started = answered(restore(RestoreStatus::Running, Some("safety-copy")));
        follow(&source, started, Duration::ZERO, &mut Recorded::default())
            .await
            .unwrap();
        assert_eq!(*source.asked.borrow(), 1);
    }

    #[tokio::test]
    async fn it_should_keep_following_a_rollback_until_it_is_rolled_back() {
        let source = Scripted::new(vec![
            restore(RestoreStatus::RollingBack, Some("switching")),
            restore(RestoreStatus::RolledBack, None),
        ]);
        let started = answered(restore(RestoreStatus::RollingBack, Some("switching")));
        let finished = follow(&source, started, Duration::ZERO, &mut Recorded::default())
            .await
            .unwrap();
        assert_eq!(finished.status, RestoreStatus::RolledBack);
    }

    #[test]
    fn it_should_fail_with_the_server_reason_when_the_restore_failed() {
        let mut failed = restore(RestoreStatus::Failed, Some("loading"));
        failed.error = Some("pg_restore terminó con 1".to_owned());
        let error = settled(&failed).unwrap_err();
        assert_eq!(error.to_string(), "pg_restore terminó con 1");
    }

    #[test]
    fn it_should_end_a_failed_restore_with_the_deployment_failed_exit() {
        let failed = restore(RestoreStatus::Failed, Some("loading"));
        let error = settled(&failed).unwrap_err();
        assert_eq!(
            crate::exit::classify(&error),
            crate::exit::Exit::DeploymentFailed
        );
    }

    #[test]
    fn it_should_report_a_new_phase_as_a_change() {
        let mut changes = ChangeDetector::default();
        changes.changed(&restore(RestoreStatus::Running, Some("safety-copy")));
        assert!(changes.changed(&restore(RestoreStatus::Running, Some("loading"))));
    }

    #[test]
    fn it_should_not_repeat_a_phase_already_printed() {
        let mut changes = ChangeDetector::default();
        changes.changed(&restore(RestoreStatus::Running, Some("loading")));
        assert!(!changes.changed(&restore(RestoreStatus::Running, Some("loading"))));
    }

    #[test]
    fn it_should_say_how_long_a_running_phase_has_taken_on_a_terminal() {
        let line = theme::silenced(|| running_phase_line("loading", Some(12_000)));
        assert_eq!(line, "  ● cargando los datos, lleva 12,0s");
    }

    #[test]
    fn it_should_announce_a_phase_without_a_time_in_a_log() {
        let line = theme::silenced(|| running_phase_line("loading", None));
        assert_eq!(line, "  ● cargando los datos…");
    }

    #[test]
    fn it_should_say_how_long_a_finished_phase_took() {
        let line = theme::silenced(|| finished_phase_line("loading", Some(3_200), false));
        assert_eq!(line, "  ✔ cargando los datos  3,2s");
    }
}
