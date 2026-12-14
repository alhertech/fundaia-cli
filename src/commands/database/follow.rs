use std::time::{Duration, Instant};

use anyhow::Result;
use owo_colors::{OwoColorize, Style};

use super::wording::{approximately, remaining_seconds};
use crate::api::client::{Answer, ApiClient};
use crate::api::models::database_updates::{PhaseStatus, Upgrade, UpgradePhase, UpgradeStatus};
use crate::output;
use crate::render::progress::ProgressLine;
use crate::render::table::display_width;
use crate::render::time::{elapsed, format_millis};
use crate::render::{sanitise, theme};

pub const POLL_INTERVAL: Duration = Duration::from_secs(2);

pub trait UpgradeSource {
    async fn upgrade(&self, upgrade_id: &str) -> Result<Answer<Upgrade>>;
}

impl UpgradeSource for ApiClient {
    async fn upgrade(&self, upgrade_id: &str) -> Result<Answer<Upgrade>> {
        self.database_upgrade(upgrade_id).await
    }
}

pub trait UpgradeObserver {
    fn seen(&mut self, answer: &Answer<Upgrade>);
}

pub async fn follow(
    source: &impl UpgradeSource,
    started: Answer<Upgrade>,
    interval: Duration,
    observer: &mut impl UpgradeObserver,
) -> Result<Upgrade> {
    let mut current = started;
    loop {
        observer.seen(&current);
        if !current.body.status.in_flight() {
            return Ok(current.body);
        }
        tokio::time::sleep(interval).await;
        current = source.upgrade(&current.body.id).await?;
    }
}

type Signature = (UpgradeStatus, Option<String>, Vec<PhaseStatus>);

fn signature(upgrade: &Upgrade) -> Signature {
    (
        upgrade.status,
        upgrade.phase.clone(),
        upgrade.phases.iter().map(|phase| phase.status).collect(),
    )
}

#[derive(Default)]
pub struct ChangeDetector {
    last: Option<Signature>,
}

impl ChangeDetector {
    pub fn changed(&mut self, upgrade: &Upgrade) -> bool {
        let now = signature(upgrade);
        if self.last.as_ref() == Some(&now) {
            return false;
        }
        self.last = Some(now);
        true
    }
}

#[derive(Default)]
pub struct JsonLines {
    changes: ChangeDetector,
}

impl UpgradeObserver for JsonLines {
    fn seen(&mut self, answer: &Answer<Upgrade>) {
        if self.changes.changed(&answer.body) {
            output::emit(&answer.raw);
        }
    }
}

pub struct PhaseView {
    progress: ProgressLine,
    began: Instant,
    printed: Vec<(String, PhaseStatus)>,
    running: Option<(String, Instant)>,
}

impl PhaseView {
    pub fn new() -> Self {
        Self {
            progress: ProgressLine::new(false),
            began: Instant::now(),
            printed: Vec::new(),
            running: None,
        }
    }

    pub fn finish(&mut self) {
        self.progress.clear();
    }

    fn print_settled(&mut self, phases: &[UpgradePhase], width: usize) {
        let fresh: Vec<&UpgradePhase> = phases
            .iter()
            .filter(|phase| is_settled(phase.status))
            .filter(|phase| {
                !self
                    .printed
                    .iter()
                    .any(|(key, status)| *key == phase.key && *status == phase.status)
            })
            .collect();
        if fresh.is_empty() {
            return;
        }
        self.progress.clear();
        for phase in fresh {
            println!("{}", phase_line(phase, width));
            self.printed.push((phase.key.clone(), phase.status));
        }
    }

    fn show_running(&mut self, phases: &[UpgradePhase]) {
        let Some(phase) = phases
            .iter()
            .find(|phase| phase.status == PhaseStatus::Running)
        else {
            return;
        };

        let started_now = self
            .running
            .as_ref()
            .is_none_or(|(key, _)| *key != phase.key);
        if started_now {
            self.running = Some((phase.key.clone(), Instant::now()));
        }
        let running_for = self
            .running
            .as_ref()
            .map_or(Duration::ZERO, |(_, since)| since.elapsed());

        let line = format!(
            "  {} {}: lleva {}, quedan {}",
            theme::PENDING.style(theme::accent()),
            sanitise::plain(&phase.label),
            format_millis(self.began.elapsed().as_millis() as i64),
            approximately(remaining_seconds(phases, running_for)),
        );
        if self.progress.is_interactive() {
            self.progress.draw(&line);
        } else if started_now {
            println!("{line}");
        }
    }
}

impl UpgradeObserver for PhaseView {
    fn seen(&mut self, answer: &Answer<Upgrade>) {
        let phases = &answer.body.phases;
        self.print_settled(phases, label_width(phases));
        self.show_running(phases);
    }
}

pub fn label_width(phases: &[UpgradePhase]) -> usize {
    phases
        .iter()
        .map(|phase| display_width(&sanitise::plain(&phase.label)))
        .max()
        .unwrap_or(0)
}

pub fn phase_line(phase: &UpgradePhase, width: usize) -> String {
    let (glyph, style, detail) = match phase.status {
        PhaseStatus::Done => (theme::CHECK, theme::success(), took(phase)),
        PhaseStatus::Failed => (theme::CROSS, theme::danger(), took(phase)),
        PhaseStatus::Skipped => (theme::SKIP, theme::muted(), "omitida".to_owned()),
        PhaseStatus::Undone => ("↶", theme::warning(), "deshecha".to_owned()),
        PhaseStatus::Running => ("●", theme::accent(), "en curso".to_owned()),
        PhaseStatus::Pending => (
            theme::PENDING,
            theme::muted(),
            approximately(phase.estimated_seconds),
        ),
        PhaseStatus::Unknown => ("?", theme::muted(), String::new()),
    };
    let label = sanitise::plain(&phase.label);
    let padding = " ".repeat(width.saturating_sub(display_width(&label)));
    format!(
        "  {} {label}{padding}  {}",
        glyph.style(style),
        detail.style(muted_unless_failed(phase.status)),
    )
}

fn took(phase: &UpgradePhase) -> String {
    phase
        .started_at
        .as_deref()
        .map_or_else(String::new, |started| {
            elapsed(started, phase.finished_at.as_deref())
        })
}

fn muted_unless_failed(status: PhaseStatus) -> Style {
    if status == PhaseStatus::Failed {
        theme::danger()
    } else {
        theme::muted()
    }
}

fn is_settled(status: PhaseStatus) -> bool {
    matches!(
        status,
        PhaseStatus::Done | PhaseStatus::Failed | PhaseStatus::Skipped | PhaseStatus::Undone
    )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;

    use super::*;
    use crate::api::models::database_updates::{UpgradeEstimate, UpgradeKind};

    fn upgrade(status: UpgradeStatus, phase_statuses: &[PhaseStatus]) -> Upgrade {
        Upgrade {
            id: "dbu_x".to_owned(),
            service_environment_id: "sve_db".to_owned(),
            kind: UpgradeKind::Major,
            from_version: Some("16.13".to_owned()),
            to_version: Some("18.7".to_owned()),
            status,
            phase: None,
            phases: phase_statuses
                .iter()
                .enumerate()
                .map(|(index, status)| UpgradePhase {
                    key: format!("phase-{index}"),
                    label: format!("Fase {index}"),
                    status: *status,
                    estimated_seconds: 10,
                    started_at: None,
                    finished_at: None,
                })
                .collect(),
            estimate: UpgradeEstimate {
                total_seconds: 140,
                downtime_seconds: 120,
            },
            started_at: "2026-11-16T12:00:00.000Z".to_owned(),
            finished_at: None,
            error: None,
            rollback_available_until: None,
            started_by: None,
        }
    }

    fn answered(body: Upgrade) -> Answer<Upgrade> {
        Answer {
            raw: serde_json::Value::Null,
            body,
        }
    }

    struct Scripted {
        answers: RefCell<VecDeque<Upgrade>>,
        asked: RefCell<usize>,
    }

    impl Scripted {
        fn new(answers: Vec<Upgrade>) -> Self {
            Self {
                answers: RefCell::new(answers.into()),
                asked: RefCell::new(0),
            }
        }
    }

    impl UpgradeSource for Scripted {
        async fn upgrade(&self, _upgrade_id: &str) -> Result<Answer<Upgrade>> {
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
        statuses: Vec<UpgradeStatus>,
    }

    impl UpgradeObserver for Recorded {
        fn seen(&mut self, answer: &Answer<Upgrade>) {
            self.statuses.push(answer.body.status);
        }
    }

    fn major_run() -> Vec<Upgrade> {
        use PhaseStatus::*;
        vec![
            upgrade(UpgradeStatus::Running, &[Done, Running, Pending]),
            upgrade(UpgradeStatus::Running, &[Done, Done, Running]),
            upgrade(UpgradeStatus::Succeeded, &[Done, Done, Done]),
        ]
    }

    #[tokio::test]
    async fn it_should_follow_an_upgrade_until_it_succeeds() {
        let source = Scripted::new(major_run());
        let started = answered(upgrade(UpgradeStatus::Running, &[PhaseStatus::Running]));
        let finished = follow(&source, started, Duration::ZERO, &mut Recorded::default())
            .await
            .unwrap();
        assert_eq!(finished.status, UpgradeStatus::Succeeded);
    }

    #[tokio::test]
    async fn it_should_show_every_state_it_reads_to_the_observer() {
        let source = Scripted::new(major_run());
        let started = answered(upgrade(UpgradeStatus::Running, &[PhaseStatus::Running]));
        let mut recorded = Recorded::default();
        follow(&source, started, Duration::ZERO, &mut recorded)
            .await
            .unwrap();
        assert_eq!(recorded.statuses.len(), 4);
    }

    #[tokio::test]
    async fn it_should_stop_asking_once_the_upgrade_failed() {
        use PhaseStatus::*;
        let source = Scripted::new(vec![
            upgrade(UpgradeStatus::Failed, &[Done, Failed, Pending]),
            upgrade(UpgradeStatus::Running, &[Done, Done, Running]),
        ]);
        let started = answered(upgrade(UpgradeStatus::Running, &[Running]));
        follow(&source, started, Duration::ZERO, &mut Recorded::default())
            .await
            .unwrap();
        assert_eq!(*source.asked.borrow(), 1);
    }

    #[tokio::test]
    async fn it_should_not_ask_again_about_an_upgrade_that_started_settled() {
        let source = Scripted::new(Vec::new());
        let started = answered(upgrade(UpgradeStatus::Succeeded, &[PhaseStatus::Done]));
        follow(&source, started, Duration::ZERO, &mut Recorded::default())
            .await
            .unwrap();
        assert_eq!(*source.asked.borrow(), 0);
    }

    #[test]
    fn it_should_report_a_state_it_has_not_seen_as_a_change() {
        let mut changes = ChangeDetector::default();
        changes.changed(&upgrade(UpgradeStatus::Running, &[PhaseStatus::Running]));
        assert!(changes.changed(&upgrade(
            UpgradeStatus::Running,
            &[PhaseStatus::Done, PhaseStatus::Running]
        )));
    }

    #[test]
    fn it_should_not_repeat_a_state_already_printed() {
        let mut changes = ChangeDetector::default();
        changes.changed(&upgrade(UpgradeStatus::Running, &[PhaseStatus::Running]));
        assert!(!changes.changed(&upgrade(UpgradeStatus::Running, &[PhaseStatus::Running])));
    }

    #[test]
    fn it_should_say_how_long_a_finished_phase_took() {
        let mut phase = upgrade(UpgradeStatus::Running, &[PhaseStatus::Done]).phases[0].clone();
        phase.started_at = Some("2026-11-16T12:00:00.000Z".to_owned());
        phase.finished_at = Some("2026-11-16T12:00:38.000Z".to_owned());
        let line = theme::silenced(|| phase_line(&phase, 0));
        assert_eq!(line, "  ✔ Fase 0  38,0s");
    }
}
