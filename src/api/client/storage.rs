use super::*;
use crate::api::models::backups::{
    PlatformBackups, RestoreAnswer, RestoreMode, RestoreRequest, RestoresPage,
};

impl ApiClient {
    pub async fn backups(&self, service_environment_id: &str) -> Result<Answer<BackupsPage>> {
        self.get_answer(&format!(
            "/api/infra/services/{service_environment_id}/backups"
        ))
        .await
    }

    pub async fn backup(&self, backup_id: &str) -> Result<Answer<BackupTaken>> {
        self.get_answer(&format!("/api/infra/backups/{backup_id}"))
            .await
    }

    pub async fn take_backup(&self, service_environment_id: &str) -> Result<Backup> {
        Ok(self
            .post_empty::<BackupTaken>(&format!(
                "/api/infra/services/{service_environment_id}/backups"
            ))
            .await?
            .backup)
    }

    pub async fn schedule_backups(
        &self,
        service_environment_id: &str,
        schedules: &[String],
    ) -> Result<Vec<String>> {
        Ok(self
            .put::<BackupSchedules, _>(
                &format!("/api/infra/services/{service_environment_id}/backups/schedule"),
                &serde_json::json!({ "schedules": schedules }),
            )
            .await?
            .schedules)
    }

    pub async fn restore_backup(
        &self,
        backup_id: &str,
        mode: RestoreMode,
        environment_name: Option<&str>,
    ) -> Result<Answer<RestoreAnswer>> {
        let request = RestoreRequest {
            mode,
            environment_name,
            confirm: self.confirm.as_deref(),
        };
        self.post_answer(&format!("/api/infra/backups/{backup_id}/restore"), &request)
            .await
    }

    pub async fn backup_restore(&self, restore_id: &str) -> Result<Answer<RestoreAnswer>> {
        self.get_answer(&format!("/api/infra/restores/{restore_id}"))
            .await
    }

    pub async fn rollback_restore(&self, restore_id: &str) -> Result<Answer<RestoreAnswer>> {
        self.post_answer(
            &self.released(&format!("/api/infra/restores/{restore_id}/rollback")),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn service_restores(
        &self,
        service_environment_id: &str,
    ) -> Result<Answer<RestoresPage>> {
        self.get_answer(&format!(
            "/api/infra/services/{service_environment_id}/restores"
        ))
        .await
    }

    pub async fn platform_backups(&self) -> Result<Answer<PlatformBackups>> {
        self.get_answer("/api/infra/platform/backups").await
    }

    pub async fn lock_backup(&self, backup_id: &str, locked: bool) -> Result<Backup> {
        Ok(self
            .put::<BackupTaken, _>(
                &format!("/api/infra/backups/{backup_id}/lock"),
                &serde_json::json!({ "locked": locked }),
            )
            .await?
            .backup)
    }

    pub async fn delete_backup(&self, backup_id: &str) -> Result<()> {
        self.delete(&format!("/api/infra/backups/{backup_id}"))
            .await
    }

    pub async fn project_export(&self, project_id: &str) -> Result<Answer<ExportPage>> {
        self.get_answer(&format!("/api/infra/projects/{project_id}/export"))
            .await
    }

    pub async fn prepare_project_export(&self, project_id: &str) -> Result<Answer<ExportPage>> {
        self.post_answer(
            &format!("/api/infra/projects/{project_id}/export"),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn open_backup_download(&self, backup_id: &str) -> Result<reqwest::Response> {
        let response = self
            .unbounded_request(
                Method::GET,
                &format!("/api/infra/backups/{backup_id}/download"),
                None::<&()>,
            )
            .send()
            .await?;
        if !response.status().is_success() {
            Self::check(response).await?;
            bail!("the server refused the archive");
        }
        Ok(response)
    }

    pub async fn volumes(&self, service_environment_id: &str) -> Result<Vec<Volume>> {
        Ok(self
            .get::<VolumesPage>(&format!(
                "/api/infra/services/{service_environment_id}/volumes"
            ))
            .await?
            .volumes)
    }

    pub async fn attach_volume(
        &self,
        service_environment_id: &str,
        mount_path: &str,
    ) -> Result<Volume> {
        Ok(self
            .post::<VolumeAttached, _>(
                &format!("/api/infra/services/{service_environment_id}/volumes"),
                &serde_json::json!({ "mountPath": mount_path }),
            )
            .await?
            .volume)
    }

    pub async fn resize_volume(&self, volume_id: &str, size_limit_mb: u64) -> Result<Volume> {
        Ok(self
            .patch_for::<VolumeAttached, _>(
                &format!("/api/infra/volumes/{volume_id}"),
                &serde_json::json!({ "sizeLimitMb": size_limit_mb }),
            )
            .await?
            .volume)
    }

    pub async fn detach_volume(&self, volume_id: &str) -> Result<()> {
        self.delete(&self.released(&format!("/api/infra/volumes/{volume_id}")))
            .await
    }
}
