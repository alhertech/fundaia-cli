use owo_colors::Style;

use crate::api::models::backups::{
    Backup, BackupMethod, InPlaceRestore, Replica, ReplicaKind, Restorable, RestoreMode,
    RestoreStatus,
};
use crate::render::table::truncate;
use crate::render::time::format_millis;
use crate::render::{sanitise, theme};

const ERROR_WIDTH_IN_TABLE: usize = 40;

pub fn origin(schedule: Option<&str>) -> String {
    match schedule {
        None => "a mano".to_owned(),
        Some("daily") => "diaria".to_owned(),
        Some("weekly") => "semanal".to_owned(),
        Some("monthly") => "mensual".to_owned(),
        Some(other) => sanitise::plain(other),
    }
}

pub fn method_short(method: BackupMethod) -> &'static str {
    match method {
        BackupMethod::Volume => "volumen",
        BackupMethod::PostgresDump => "volcado",
        BackupMethod::Unknown => "desconocido",
    }
}

pub fn method_long(method: BackupMethod) -> &'static str {
    match method {
        BackupMethod::Volume => "Copia del volumen",
        BackupMethod::PostgresDump => "Volcado de PostgreSQL",
        BackupMethod::Unknown => "Método desconocido",
    }
}

pub fn duration(millis: Option<u64>) -> String {
    millis
        .and_then(|millis| i64::try_from(millis).ok())
        .map_or_else(String::new, format_millis)
}

pub fn backup_phase(phase: &str) -> String {
    match phase {
        "preparing" => "preparando".to_owned(),
        "dumping" => "volcando la base".to_owned(),
        "archiving" => "empaquetando".to_owned(),
        "uploading" => "subiendo".to_owned(),
        other => sanitise::plain(other),
    }
}

pub fn restore_phase(phase: &str) -> String {
    match phase {
        "safety-copy" => "copia del estado actual".to_owned(),
        "environment" => "entorno nuevo".to_owned(),
        "new-instance" => "instancia nueva de la base".to_owned(),
        "loading" => "cargando los datos".to_owned(),
        "switching" => "cambiando, con las consultas en pausa".to_owned(),
        "stopping" => "parando el servicio".to_owned(),
        "overwriting" => "sobrescribiendo el volumen".to_owned(),
        "waking" => "despertando el servicio".to_owned(),
        "done" => "hecho".to_owned(),
        other => sanitise::plain(other),
    }
}

pub fn restore_status(status: RestoreStatus) -> &'static str {
    match status {
        RestoreStatus::Running => "en curso",
        RestoreStatus::Succeeded => "hecha",
        RestoreStatus::Failed => "falló",
        RestoreStatus::RollingBack => "volviendo atrás",
        RestoreStatus::RolledBack => "deshecha",
        RestoreStatus::Unknown => "",
    }
}

pub fn restore_status_style(status: RestoreStatus) -> Style {
    match status {
        RestoreStatus::Succeeded => theme::success(),
        RestoreStatus::Failed => theme::danger(),
        RestoreStatus::RolledBack => theme::muted(),
        _ => theme::warning(),
    }
}

pub fn restore_mode(mode: RestoreMode) -> &'static str {
    match mode {
        RestoreMode::InPlace => "encima",
        RestoreMode::NewEnvironment => "entorno nuevo",
        RestoreMode::Unknown => "",
    }
}

pub fn backup_status(backup: &Backup) -> String {
    let status = match backup.status.as_str() {
        "ready" => "lista".to_owned(),
        "running" => "en curso".to_owned(),
        "failed" => "falló".to_owned(),
        other => sanitise::plain(other),
    };
    if backup.locked {
        format!("{status}, guardada")
    } else {
        status
    }
}

pub fn backup_status_style(status: &str) -> Style {
    match status {
        "ready" => theme::success(),
        "failed" => theme::danger(),
        _ => theme::warning(),
    }
}

pub fn replica_kind(kind: ReplicaKind) -> &'static str {
    match kind {
        ReplicaKind::Encrypted => "cifrada",
        ReplicaKind::Plain => "sin cifrar",
        ReplicaKind::Unknown => "otra",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplicaState {
    Uploaded,
    Failed,
    Uploading,
}

pub fn replica_state(replica: &Replica) -> ReplicaState {
    match (&replica.uploaded_at, &replica.error) {
        (Some(_), _) => ReplicaState::Uploaded,
        (None, Some(_)) => ReplicaState::Failed,
        (None, None) => ReplicaState::Uploading,
    }
}

pub fn replica_style(state: ReplicaState) -> Style {
    match state {
        ReplicaState::Uploaded => theme::success(),
        ReplicaState::Failed => theme::danger(),
        ReplicaState::Uploading => theme::warning(),
    }
}

pub fn replica_mark(replica: &Replica, error_width: Option<usize>) -> String {
    let kind = replica_kind(replica.kind);
    match (replica_state(replica), replica.error.as_deref()) {
        (ReplicaState::Uploaded, _) => format!("{kind} ✓"),
        (ReplicaState::Failed, Some(error)) => {
            let error = sanitise::plain(error);
            let error = error_width.map_or_else(|| error.clone(), |width| truncate(&error, width));
            format!("{kind} ✗ {error}")
        }
        (ReplicaState::Failed | ReplicaState::Uploading, _) => format!("{kind} subiendo"),
    }
}

pub fn replica_location(replica: &Replica) -> String {
    let remote = sanitise::plain(&replica.remote);
    let path = sanitise::plain(&replica.path);
    if remote.is_empty() || path.is_empty() || remote.ends_with([':', '/']) {
        return format!("{remote}{path}");
    }
    format!("{remote}/{path}")
}

pub fn replicas_of(backup: &Backup) -> Vec<Replica> {
    if !backup.replicas.is_empty() {
        return backup.replicas.clone();
    }
    if backup.replicated_at.is_none() && backup.replication_error.is_none() {
        return Vec::new();
    }
    vec![Replica {
        kind: ReplicaKind::Encrypted,
        remote: String::new(),
        path: String::new(),
        uploaded_at: backup.replicated_at.clone(),
        error: backup.replication_error.clone(),
    }]
}

pub fn drive_column(backup: &Backup) -> (String, Style) {
    let replicas = replicas_of(backup);
    if replicas.is_empty() {
        return (String::new(), theme::muted());
    }
    let text = replicas
        .iter()
        .map(|replica| replica_mark(replica, Some(ERROR_WIDTH_IN_TABLE)))
        .collect::<Vec<_>>()
        .join(", ");
    let states: Vec<ReplicaState> = replicas.iter().map(replica_state).collect();
    let worst = [
        ReplicaState::Failed,
        ReplicaState::Uploading,
        ReplicaState::Uploaded,
    ]
    .into_iter()
    .find(|state| states.contains(state))
    .unwrap_or(ReplicaState::Uploaded);
    (text, replica_style(worst))
}

pub fn stop_notice(seconds: Option<u64>) -> String {
    match seconds {
        Some(seconds) => format!(
            "El servicio estará parado unos {seconds} s mientras se sobrescribe el volumen."
        ),
        None => "El servicio estará parado mientras se sobrescribe el volumen; no hay estimación de cuánto.".to_owned(),
    }
}

pub fn in_place_sentence(restorable: &Restorable, stop_seconds: Option<u64>) -> String {
    match restorable.in_place {
        InPlaceRestore::NoDowntime => {
            "sin cortar el servicio, aunque las consultas esperan unos segundos mientras cambia"
                .to_owned()
        }
        InPlaceRestore::StopsService => match stop_seconds {
            Some(seconds) => format!("para el servicio unos {seconds} s"),
            None => "para el servicio mientras se sobrescribe el volumen".to_owned(),
        },
        InPlaceRestore::Unavailable => {
            "no, porque falta el archivo en el servidor y en el remoto".to_owned()
        }
        InPlaceRestore::Unknown => "no se sabe".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn replica(kind: ReplicaKind, uploaded_at: Option<&str>, error: Option<&str>) -> Replica {
        Replica {
            kind,
            remote: "drive-crypt:".to_owned(),
            path: "espacio/tienda/production/api/data/2026/11/x.tar.gz".to_owned(),
            uploaded_at: uploaded_at.map(str::to_owned),
            error: error.map(str::to_owned),
        }
    }

    fn backup_with(replicas: Vec<Replica>) -> Backup {
        serde_json::from_value::<Backup>(serde_json::json!({
            "id": "bkp_1",
            "status": "ready",
            "createdAt": "2026-11-16T10:00:00.000Z",
        }))
        .map(|mut backup| {
            backup.replicas = replicas;
            backup
        })
        .unwrap()
    }

    #[test]
    fn it_should_mark_an_uploaded_encrypted_replica_with_a_tick() {
        let uploaded = replica(ReplicaKind::Encrypted, Some("2026-11-16T10:01:00Z"), None);
        assert_eq!(replica_mark(&uploaded, None), "cifrada ✓");
    }

    #[test]
    fn it_should_mark_a_replica_still_on_its_way_as_uploading() {
        let pending = replica(ReplicaKind::Plain, None, None);
        assert_eq!(replica_mark(&pending, None), "sin cifrar subiendo");
    }

    #[test]
    fn it_should_show_why_a_replica_failed() {
        let failed = replica(ReplicaKind::Plain, None, Some("cuota de Drive superada"));
        assert_eq!(
            replica_mark(&failed, None),
            "sin cifrar ✗ cuota de Drive superada"
        );
    }

    #[test]
    fn it_should_shorten_a_long_error_inside_the_table() {
        let failed = replica(ReplicaKind::Plain, None, Some("abcdefghijklmnop"));
        assert_eq!(replica_mark(&failed, Some(6)), "sin cifrar ✗ abcde…");
    }

    #[test]
    fn it_should_write_the_drive_path_right_after_a_bare_remote() {
        let uploaded = replica(ReplicaKind::Encrypted, Some("2026-11-16T10:01:00Z"), None);
        assert_eq!(
            replica_location(&uploaded),
            "drive-crypt:espacio/tienda/production/api/data/2026/11/x.tar.gz"
        );
    }

    #[test]
    fn it_should_put_a_slash_between_a_remote_folder_and_the_path() {
        let mut uploaded = replica(ReplicaKind::Encrypted, None, None);
        uploaded.remote = "drive-crypt:copias".to_owned();
        uploaded.path = "espacio/x.tar.gz".to_owned();
        assert_eq!(
            replica_location(&uploaded),
            "drive-crypt:copias/espacio/x.tar.gz"
        );
    }

    #[test]
    fn it_should_put_both_replicas_in_the_drive_column() {
        let backup = backup_with(vec![
            replica(ReplicaKind::Encrypted, Some("2026-11-16T10:01:00Z"), None),
            replica(ReplicaKind::Plain, None, None),
        ]);
        assert_eq!(drive_column(&backup).0, "cifrada ✓, sin cifrar subiendo");
    }

    #[test]
    fn it_should_read_an_older_server_replication_as_the_encrypted_replica() {
        let mut backup = backup_with(Vec::new());
        backup.replicated_at = Some("2026-11-16T10:01:00Z".to_owned());
        assert_eq!(drive_column(&backup).0, "cifrada ✓");
    }

    #[test]
    fn it_should_leave_the_drive_column_empty_for_a_copy_never_sent() {
        assert_eq!(drive_column(&backup_with(Vec::new())).0, "");
    }

    #[test]
    fn it_should_say_how_many_seconds_the_service_stops() {
        assert_eq!(
            stop_notice(Some(45)),
            "El servicio estará parado unos 45 s mientras se sobrescribe el volumen."
        );
    }

    #[test]
    fn it_should_name_a_postgres_dump_in_spanish() {
        assert_eq!(
            method_long(BackupMethod::PostgresDump),
            "Volcado de PostgreSQL"
        );
    }

    #[test]
    fn it_should_name_a_scheduled_origin_in_spanish() {
        assert_eq!(origin(Some("weekly")), "semanal");
    }

    #[test]
    fn it_should_name_a_restore_phase_in_spanish() {
        assert_eq!(
            restore_phase("switching"),
            "cambiando, con las consultas en pausa"
        );
    }

    #[test]
    fn it_should_show_a_restore_phase_it_does_not_know_as_it_came() {
        assert_eq!(restore_phase("verifying"), "verifying");
    }

    #[test]
    fn it_should_write_a_duration_in_seconds() {
        assert_eq!(duration(Some(8_123)), "8,1s");
    }

    #[test]
    fn it_should_write_no_duration_while_a_copy_runs() {
        assert_eq!(duration(None), "");
    }
}
