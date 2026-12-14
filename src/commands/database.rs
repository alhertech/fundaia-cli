mod follow;
mod wording;

use anyhow::Result;
use owo_colors::OwoColorize;

use crate::api::client::{Answer, ApiClient};
use crate::api::models::database_updates::{
    DatabaseUpdates, Offer, UpdateKind, Upgrade, UpgradeKind, UpgradeStatus, UpgradeTarget,
};
use crate::api::models::Service;
use crate::exit::{DatabaseUpgradeFailed, Refused};
use crate::output::Format;
use crate::render::table::display_width;
use crate::render::time::{calendar_day, elapsed, epoch_millis, now_millis, when};
use crate::render::{sanitise, theme};
use follow::{follow, label_width, phase_line, JsonLines, PhaseView, POLL_INTERVAL};
use wording::{
    disk_warning, estimate_sentence, kind_word, status_word, upgrade_kind_word, version_of,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Newest,
    Minor,
    Major,
    MajorTo(u32),
}

impl Wanted {
    pub fn from_flags(minor: bool, major: bool, to: Option<u32>) -> Self {
        match (minor, major, to) {
            (true, _, _) => Wanted::Minor,
            (_, _, Some(target)) => Wanted::MajorTo(target),
            (_, true, None) => Wanted::Major,
            _ => Wanted::Newest,
        }
    }
}

pub struct UpgradeRequest<'a> {
    pub project: &'a str,
    pub service: &'a str,
    pub wanted: Wanted,
    pub detach: bool,
}

pub async fn updates(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    check: bool,
    format: Format,
) -> Result<()> {
    let (project, service) = client.locate(project_reference, service_reference).await?;
    let answer = if check {
        client.check_database_updates(&service.id).await?
    } else {
        client.database_updates(&service.id).await?
    };
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }

    let updates = &answer.body;
    println!();
    println!(
        "  {}: PostgreSQL {}{}",
        sanitise::plain(&service.name).style(theme::strong()),
        version_of(&updates.current),
        updates
            .checked_at
            .as_deref()
            .map_or_else(String::new, |checked| format!(
                ", comprobado {}",
                when(checked)
            ))
            .style(theme::muted()),
    );
    println!();

    if !updates.pooler.enabled {
        print_without_pooler(&project.slug, &service.slug, updates);
        return Ok(());
    }
    if updates.available.is_empty() {
        println!("  {} Está al día.", theme::CHECK.style(theme::success()));
    }
    let width = updates
        .available
        .iter()
        .map(|offer| display_width(&sanitise::plain(&offer.to_version)))
        .max()
        .unwrap_or(0);
    for offer in &updates.available {
        print_offer(offer, width);
    }

    if let Some(running) = &updates.running {
        println!();
        println!(
            "  {} {} (en curso, `fundaia database show {}`)",
            "●".style(theme::accent()),
            running_phase_label(running),
            running.id,
        );
    }
    if let Some(last) = updates
        .last
        .as_ref()
        .filter(|last| can_roll_back(last, now_millis()))
    {
        println!();
        println!("  {}", rollback_offer(last).style(theme::muted()));
    }
    if updates.running.is_none() && !updates.available.is_empty() {
        println!();
        println!(
            "  {}",
            upgrade_hint(&project.slug, &service.slug, updates).style(theme::muted())
        );
    }
    println!();
    Ok(())
}

pub async fn upgrade(
    client: &ApiClient,
    request: UpgradeRequest<'_>,
    format: Format,
) -> Result<()> {
    let (project, service) = client.locate(request.project, request.service).await?;
    let updates = client.database_updates(&service.id).await?;
    if !updates.body.pooler.enabled {
        return Err(Refused::invalid(format!(
            "{} {}",
            pooler_missing(&updates.body),
            pooler_hint(&project.slug, &service.slug)
        ))
        .into());
    }

    let Some(offer) = choose(&updates.body, request.wanted)? else {
        if format.answered_in_json(&updates.raw) {
            return Ok(());
        }
        print_nothing_to_do(&service, &updates.body);
        return Ok(());
    };

    if !format.is_json() {
        print_intro(&service, &updates.body, offer, request.wanted);
    }
    let started = client
        .start_database_upgrade(&service.id, UpgradeTarget::of(offer))
        .await?;
    await_upgrade(client, &service, started, request.detach, format).await
}

pub async fn pooler(
    client: &ApiClient,
    project_reference: &str,
    service_reference: &str,
    detach: bool,
    format: Format,
) -> Result<()> {
    let (_, service) = client.locate(project_reference, service_reference).await?;
    let updates = client.database_updates(&service.id).await?;
    if updates.body.pooler.enabled {
        if format.answered_in_json(&updates.raw) {
            return Ok(());
        }
        println!();
        println!(
            "  {} {} ya tiene el pooler delante.",
            theme::CHECK.style(theme::success()),
            sanitise::plain(&service.name).style(theme::strong()),
        );
        println!();
        return Ok(());
    }

    if !format.is_json() {
        println!();
        println!(
            "  {} Poniendo el pooler delante de {}",
            theme::ARROW.style(theme::accent()),
            sanitise::plain(&service.name).style(theme::strong()),
        );
        println!(
            "    Las apps conectadas se redesplegarán una vez, sin cortar peticiones; desde entonces tienen `DATABASE_URL` (por el pooler) y `DIRECT_DATABASE_URL` (sesión, para migraciones y LISTEN)."
        );
        println!();
    }
    let started = client.enable_database_pooler(&service.id).await?;
    await_upgrade(client, &service, started, detach, format).await
}

async fn await_upgrade(
    client: &ApiClient,
    service: &Service,
    started: Answer<Upgrade>,
    detach: bool,
    format: Format,
) -> Result<()> {
    if detach {
        if format.answered_in_json(&started.raw) {
            return Ok(());
        }
        println!(
            "  {} {}; sigue con `fundaia database show {}`",
            theme::CHECK.style(theme::success()),
            started.body.id,
            started.body.id,
        );
        println!();
        return Ok(());
    }

    let finished = if format.is_json() {
        follow(client, started, POLL_INTERVAL, &mut JsonLines::default()).await?
    } else {
        let mut view = PhaseView::new();
        let finished = follow(client, started, POLL_INTERVAL, &mut view).await;
        view.finish();
        let finished = finished?;
        print_outcome(service, &finished);
        finished
    };
    settled(&finished)
}

pub async fn show(client: &ApiClient, upgrade_id: &str, format: Format) -> Result<()> {
    let answer = client.database_upgrade(upgrade_id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    print_upgrade(&answer.body);
    Ok(())
}

pub async fn rollback(client: &ApiClient, upgrade_id: &str, format: Format) -> Result<()> {
    let answer = client.rollback_database_upgrade(upgrade_id).await?;
    if format.answered_in_json(&answer.raw) {
        return Ok(());
    }
    let upgrade = &answer.body;
    println!();
    println!(
        "  {} Volviendo a PostgreSQL {}, lo escrito desde la actualización se conserva",
        "↶".style(theme::warning()),
        upgrade
            .from_version
            .as_deref()
            .map_or_else(|| "anterior".to_owned(), sanitise::plain)
            .style(theme::strong()),
    );
    println!(
        "  {}",
        format!("Sigue con `fundaia database show {}`", upgrade.id).style(theme::muted())
    );
    println!();
    Ok(())
}

fn choose(updates: &DatabaseUpdates, wanted: Wanted) -> Result<Option<&Offer>> {
    let major = updates.offered(UpdateKind::Major);
    let minor = updates.offered(UpdateKind::Minor);
    match wanted {
        Wanted::Newest => Ok(major.or(minor)),
        Wanted::Minor => Ok(minor),
        Wanted::Major => Ok(major),
        Wanted::MajorTo(target) => match major {
            Some(offer) if offer.to_major == target => Ok(Some(offer)),
            None if target == updates.current.major => Ok(None),
            Some(offer) => Err(Refused::invalid(format!(
                "PostgreSQL {target} no se ofrece, porque la mayor nueva es la {}",
                offer.to_major
            ))
            .into()),
            None => Err(Refused::invalid(format!(
                "PostgreSQL {target} no se ofrece, porque no hay mayor nueva y la base está en la {}",
                updates.current.major
            ))
            .into()),
        },
    }
}

fn settled(upgrade: &Upgrade) -> Result<()> {
    if upgrade.status == UpgradeStatus::Succeeded {
        return Ok(());
    }
    Err(DatabaseUpgradeFailed(upgrade.error.as_deref().map_or_else(
        || format!("la actualización {} no terminó bien", upgrade.id),
        sanitise::plain,
    ))
    .into())
}

fn pooler_missing(updates: &DatabaseUpdates) -> String {
    updates.blocked_reason.as_deref().map_or_else(
        || "Esta base aún no tiene el pooler delante.".to_owned(),
        sanitise::plain,
    )
}

fn pooler_hint(project: &str, service: &str) -> String {
    format!("Actívalo con `fundaia database pooler {project} {service}`.")
}

fn print_without_pooler(project: &str, service: &str, updates: &DatabaseUpdates) {
    println!("  {}", pooler_missing(updates).style(theme::warning()));
    match updates
        .pooler
        .migration
        .as_ref()
        .filter(|migration| migration.status.in_flight())
    {
        Some(migration) => println!(
            "  {} {} (en curso, `fundaia database show {}`)",
            "●".style(theme::accent()),
            running_phase_label(migration),
            migration.id,
        ),
        None => println!("  {}", pooler_hint(project, service).style(theme::muted())),
    }
    println!();
}

fn can_roll_back(upgrade: &Upgrade, now: i64) -> bool {
    upgrade.kind == UpgradeKind::Major
        && upgrade.status == UpgradeStatus::Succeeded
        && upgrade
            .rollback_available_until
            .as_deref()
            .and_then(epoch_millis)
            .is_some_and(|until| until > now)
}

fn rollback_offer(upgrade: &Upgrade) -> String {
    format!(
        "Se puede volver a PostgreSQL {} hasta el {} con `fundaia database rollback {}`",
        upgrade
            .from_version
            .as_deref()
            .map_or_else(|| "anterior".to_owned(), sanitise::plain),
        upgrade
            .rollback_available_until
            .as_deref()
            .map_or_else(|| "final del plazo".to_owned(), calendar_day),
        upgrade.id,
    )
}

fn upgrade_hint(project: &str, service: &str, updates: &DatabaseUpdates) -> String {
    let command = format!("fundaia database upgrade {project} {service}");
    match (
        updates.offered(UpdateKind::Major),
        updates.offered(UpdateKind::Minor),
    ) {
        (Some(_), Some(_)) => {
            format!("Para actualizar, usa `{command} --major` o `{command} --minor`")
        }
        _ => format!("Para actualizar, usa `{command}`"),
    }
}

fn running_phase_label(upgrade: &Upgrade) -> String {
    upgrade
        .phases
        .iter()
        .find(|phase| Some(&phase.key) == upgrade.phase.as_ref())
        .map_or_else(
            || status_word(upgrade.status).to_owned(),
            |phase| sanitise::plain(&phase.label),
        )
}

fn print_offer(offer: &Offer, width: usize) {
    let version = sanitise::plain(&offer.to_version);
    let padding = " ".repeat(width.saturating_sub(display_width(&version)));
    println!(
        "  {}  {}{padding}  {}",
        kind_word(offer.kind).style(theme::accent()),
        version.style(theme::strong()),
        estimate_sentence(&offer.estimate),
    );
    if let Some(warning) = disk_warning(&offer.estimate) {
        println!(
            "  {}  {}  {}",
            " ".repeat(5),
            " ".repeat(width),
            warning.style(theme::warning())
        );
    }
}

fn print_nothing_to_do(service: &Service, updates: &DatabaseUpdates) {
    println!();
    match updates.available.first() {
        None => println!(
            "  {} {} está al día, con PostgreSQL {}.",
            theme::CHECK.style(theme::success()),
            sanitise::plain(&service.name).style(theme::strong()),
            version_of(&updates.current),
        ),
        Some(other) => println!(
            "  {} No hay otra versión de ese tipo, pero sí la {} {}, con `--{}`.",
            theme::CHECK.style(theme::success()),
            kind_word(other.kind),
            sanitise::plain(&other.to_version),
            flag_of(other.kind),
        ),
    }
    println!();
}

fn print_intro(service: &Service, updates: &DatabaseUpdates, offer: &Offer, wanted: Wanted) {
    println!();
    println!(
        "  {} {}: PostgreSQL {} → {} ({})",
        theme::ARROW.style(theme::accent()),
        sanitise::plain(&service.name).style(theme::strong()),
        version_of(&updates.current),
        sanitise::plain(&offer.to_version).style(theme::strong()),
        kind_word(offer.kind),
    );
    if wanted == Wanted::Newest {
        println!(
            "    {}",
            picked_for_you(updates, offer).style(theme::muted())
        );
    }
    println!("    {}", estimate_sentence(&offer.estimate));
    if let Some(warning) = disk_warning(&offer.estimate) {
        println!("    {}", warning.style(theme::warning()));
    }
    println!();
}

fn picked_for_you(updates: &DatabaseUpdates, offer: &Offer) -> String {
    let other = updates
        .available
        .iter()
        .find(|candidate| candidate.kind != offer.kind);
    match (offer.kind, other) {
        (UpdateKind::Major, Some(minor)) => format!(
            "Sin --minor ni --major va la mayor; la menor {} sigue disponible con --minor.",
            sanitise::plain(&minor.to_version)
        ),
        (UpdateKind::Major, None) => "Sin --minor ni --major va la mayor.".to_owned(),
        (UpdateKind::Minor, _) => {
            "Sin --minor ni --major va la menor, porque no hay mayor nueva.".to_owned()
        }
    }
}

fn flag_of(kind: UpdateKind) -> &'static str {
    match kind {
        UpdateKind::Minor => "minor",
        UpdateKind::Major => "major",
    }
}

fn print_outcome(service: &Service, upgrade: &Upgrade) {
    let took = elapsed(&upgrade.started_at, upgrade.finished_at.as_deref());
    println!();
    if upgrade.status == UpgradeStatus::Succeeded {
        println!(
            "  {} {} {} tras {}",
            theme::CHECK.style(theme::success()),
            sanitise::plain(&service.name).style(theme::strong()),
            arrived_at(upgrade).style(theme::strong()),
            took,
        );
        if can_roll_back(upgrade, now_millis()) {
            println!("    {}", rollback_offer(upgrade).style(theme::muted()));
        }
        println!();
        return;
    }
    println!(
        "  {} {} ({}) ha fallado tras {}",
        theme::CROSS.style(theme::danger()),
        upgrade.id,
        upgrade_kind_word(upgrade.kind),
        took,
    );
}

fn arrived_at(upgrade: &Upgrade) -> String {
    match (upgrade.kind, upgrade.to_version.as_deref()) {
        (UpgradeKind::Pooler, _) => "ya va por el pooler".to_owned(),
        (_, Some(version)) => format!("en PostgreSQL {}", sanitise::plain(version)),
        (_, None) => "actualizada".to_owned(),
    }
}

fn print_upgrade(upgrade: &Upgrade) {
    println!();
    println!(
        "  {} {}: {} {} → {} ({})",
        "●".style(status_style(upgrade.status)),
        status_word(upgrade.status).style(status_style(upgrade.status)),
        upgrade_kind_word(upgrade.kind),
        upgrade
            .from_version
            .as_deref()
            .map_or_else(|| "anterior".to_owned(), sanitise::plain),
        upgrade
            .to_version
            .as_deref()
            .map_or_else(|| "nueva".to_owned(), sanitise::plain)
            .style(theme::strong()),
        upgrade.id.as_str().style(theme::muted()),
    );
    println!();
    let width = label_width(&upgrade.phases);
    for phase in &upgrade.phases {
        println!("{}", phase_line(phase, width));
    }
    if let Some(error) = &upgrade.error {
        println!();
        println!("  {}", sanitise::plain(error).style(theme::danger()));
    }
    println!();
    if can_roll_back(upgrade, now_millis()) {
        println!("  {}", rollback_offer(upgrade).style(theme::muted()));
    }
    let took = upgrade
        .finished_at
        .as_deref()
        .map_or_else(String::new, |finished| {
            format!(", duró {}", elapsed(&upgrade.started_at, Some(finished)))
        });
    println!(
        "  {}",
        format!("empezó {}{took}", when(&upgrade.started_at)).style(theme::muted())
    );
    println!();
}

fn status_style(status: UpgradeStatus) -> owo_colors::Style {
    match status {
        UpgradeStatus::Succeeded => theme::success(),
        UpgradeStatus::Failed => theme::danger(),
        UpgradeStatus::Running | UpgradeStatus::RollingBack => theme::accent(),
        UpgradeStatus::RolledBack => theme::warning(),
        UpgradeStatus::Unknown => theme::muted(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::database_updates::{
        CurrentVersion, Estimate, EstimateBasis, PoolerState, UpgradeEstimate,
    };

    fn offer(kind: UpdateKind, to_major: u32, to_version: &str) -> Offer {
        Offer {
            kind,
            to_major,
            to_version: to_version.to_owned(),
            estimate: Estimate {
                total_seconds: 140,
                downtime_seconds: 120,
                data_bytes: 0,
                basis: EstimateBasis::Default,
                consumers: Vec::new(),
                required_free_bytes: 0,
                free_bytes: Some(0),
                fits: Some(true),
            },
        }
    }

    fn updates(available: Vec<Offer>) -> DatabaseUpdates {
        DatabaseUpdates {
            engine: "postgres".to_owned(),
            current: CurrentVersion {
                major: 16,
                version: Some("16.13".to_owned()),
            },
            available,
            checked_at: None,
            running: None,
            last: None,
            pooler: PoolerState {
                enabled: true,
                migration: None,
            },
            blocked_reason: None,
        }
    }

    fn both() -> DatabaseUpdates {
        updates(vec![
            offer(UpdateKind::Minor, 16, "16.14"),
            offer(UpdateKind::Major, 18, "18.7"),
        ])
    }

    fn succeeded_major(rollback_until: Option<&str>) -> Upgrade {
        Upgrade {
            id: "dbu_x".to_owned(),
            service_environment_id: "sve_db".to_owned(),
            kind: UpgradeKind::Major,
            from_version: Some("16.13".to_owned()),
            to_version: Some("18.7".to_owned()),
            status: UpgradeStatus::Succeeded,
            phase: None,
            phases: Vec::new(),
            estimate: UpgradeEstimate {
                total_seconds: 140,
                downtime_seconds: 120,
            },
            started_at: "2026-11-16T12:00:00.000Z".to_owned(),
            finished_at: Some("2026-11-16T12:02:10.000Z".to_owned()),
            error: None,
            rollback_available_until: rollback_until.map(str::to_owned),
            started_by: None,
        }
    }

    const NOON_16_NOV: i64 = 1_794_830_400_000;

    #[test]
    fn it_should_pick_the_major_when_nothing_is_asked_and_both_are_offered() {
        let updates = both();
        let chosen = choose(&updates, Wanted::Newest).unwrap().unwrap();
        assert_eq!(chosen.kind, UpdateKind::Major);
    }

    #[test]
    fn it_should_pick_the_minor_when_nothing_is_asked_and_no_major_is_offered() {
        let updates = updates(vec![offer(UpdateKind::Minor, 16, "16.14")]);
        let chosen = choose(&updates, Wanted::Newest).unwrap().unwrap();
        assert_eq!(chosen.kind, UpdateKind::Minor);
    }

    #[test]
    fn it_should_have_nothing_to_do_on_a_database_that_is_up_to_date() {
        assert!(choose(&updates(Vec::new()), Wanted::Newest)
            .unwrap()
            .is_none());
    }

    #[test]
    fn it_should_pick_the_minor_when_asked_even_with_a_major_offered() {
        let updates = both();
        let chosen = choose(&updates, Wanted::Minor).unwrap().unwrap();
        assert_eq!(chosen.to_version, "16.14");
    }

    #[test]
    fn it_should_take_the_major_named_with_to() {
        let updates = both();
        let chosen = choose(&updates, Wanted::MajorTo(18)).unwrap().unwrap();
        assert_eq!(chosen.to_major, 18);
    }

    #[test]
    fn it_should_refuse_a_major_that_is_not_offered_as_invalid() {
        let refused = choose(&both(), Wanted::MajorTo(17)).unwrap_err();
        assert_eq!(crate::exit::classify(&refused).code(), 4);
    }

    #[test]
    fn it_should_have_nothing_to_do_when_to_names_the_major_it_already_runs() {
        let updates = updates(vec![offer(UpdateKind::Minor, 16, "16.14")]);
        assert!(choose(&updates, Wanted::MajorTo(16)).unwrap().is_none());
    }

    #[test]
    fn it_should_read_to_as_a_major() {
        assert_eq!(
            Wanted::from_flags(false, false, Some(18)),
            Wanted::MajorTo(18)
        );
    }

    #[test]
    fn it_should_say_which_one_it_picked_and_how_to_get_the_other() {
        let updates = both();
        let major = updates.offered(UpdateKind::Major).unwrap();
        assert_eq!(
            picked_for_you(&updates, major),
            "Sin --minor ni --major va la mayor; la menor 16.14 sigue disponible con --minor."
        );
    }

    #[test]
    fn it_should_exit_eleven_when_the_upgrade_failed() {
        let mut failed = succeeded_major(None);
        failed.status = UpgradeStatus::Failed;
        failed.error = Some("restore: role \"app\" does not exist".to_owned());
        assert_eq!(
            crate::exit::classify(&settled(&failed).unwrap_err()).code(),
            11
        );
    }

    #[test]
    fn it_should_carry_the_server_s_error_when_the_upgrade_failed() {
        let mut failed = succeeded_major(None);
        failed.status = UpgradeStatus::Failed;
        failed.error = Some("verify: 3 rows missing in shop.orders".to_owned());
        assert_eq!(
            settled(&failed).unwrap_err().to_string(),
            "verify: 3 rows missing in shop.orders"
        );
    }

    #[test]
    fn it_should_succeed_when_the_upgrade_succeeded() {
        assert!(settled(&succeeded_major(None)).is_ok());
    }

    #[test]
    fn it_should_offer_a_rollback_inside_its_window() {
        let upgrade = succeeded_major(Some("2026-11-23T12:00:00.000Z"));
        assert!(can_roll_back(&upgrade, NOON_16_NOV));
    }

    #[test]
    fn it_should_not_offer_a_rollback_once_its_window_closed() {
        let upgrade = succeeded_major(Some("2026-11-15T12:00:00.000Z"));
        assert!(!can_roll_back(&upgrade, NOON_16_NOV));
    }

    #[test]
    fn it_should_name_both_flags_when_both_kinds_are_offered() {
        assert_eq!(
            upgrade_hint("tienda", "postgres", &both()),
            "Para actualizar, usa `fundaia database upgrade tienda postgres --major` o `fundaia database upgrade tienda postgres --minor`"
        );
    }

    #[test]
    fn it_should_explain_a_database_without_a_pooler_with_the_server_s_reason() {
        let mut blocked = updates(Vec::new());
        blocked.pooler.enabled = false;
        blocked.blocked_reason = Some("Sin pooler no se actualiza sin cortes.".to_owned());
        assert_eq!(
            pooler_missing(&blocked),
            "Sin pooler no se actualiza sin cortes."
        );
    }

    #[test]
    fn it_should_say_where_a_move_to_the_pooler_left_the_database() {
        let mut moved = succeeded_major(None);
        moved.kind = UpgradeKind::Pooler;
        moved.to_version = None;
        assert_eq!(arrived_at(&moved), "ya va por el pooler");
    }
}
