use super::*;

pub fn project_status_base(project_id: &str) -> String {
    format!("/api/infra/projects/{project_id}/status-page")
}

pub const PLATFORM_STATUS_BASE: &str = "/api/infra/platform-status";

fn reference(value: &str) -> String {
    utf8_percent_encode(value, NON_ALPHANUMERIC).to_string()
}

impl ApiClient {
    pub async fn status_timeline(&self, base: &str) -> Result<Answer<StatusTimelineAnswer>> {
        self.get_answer(&format!("{base}/incidents")).await
    }

    pub async fn open_status_incident(
        &self,
        base: &str,
        body: &serde_json::Value,
    ) -> Result<Answer<StatusIncidentAnswer>> {
        self.post_answer(&format!("{base}/incidents"), body).await
    }

    pub async fn post_status_update(
        &self,
        base: &str,
        incident: &str,
        body: &serde_json::Value,
    ) -> Result<Answer<StatusIncidentAnswer>> {
        self.post_answer(
            &format!("{base}/incidents/{}/updates", reference(incident)),
            body,
        )
        .await
    }

    pub async fn resolve_status_incident(
        &self,
        base: &str,
        incident: &str,
        body: &serde_json::Value,
    ) -> Result<Answer<StatusIncidentAnswer>> {
        self.post_answer(
            &format!("{base}/incidents/{}/resolve", reference(incident)),
            body,
        )
        .await
    }

    pub async fn remove_status_incident(
        &self,
        base: &str,
        incident: &str,
    ) -> Result<Answer<StatusIncidentRemoval>> {
        self.answer(
            Method::DELETE,
            &format!("{base}/incidents/{}", reference(incident)),
            None::<&()>,
        )
        .await
    }

    pub async fn schedule_status_maintenance(
        &self,
        base: &str,
        body: &serde_json::Value,
    ) -> Result<Answer<StatusMaintenanceAnswer>> {
        self.post_answer(&format!("{base}/maintenance"), body).await
    }

    pub async fn cancel_status_maintenance(
        &self,
        base: &str,
        maintenance: &str,
    ) -> Result<Answer<StatusMaintenanceAnswer>> {
        self.answer(
            Method::DELETE,
            &format!("{base}/maintenance/{}", reference(maintenance)),
            None::<&()>,
        )
        .await
    }

    pub async fn platform_status(&self) -> Result<Answer<PlatformStatusView>> {
        self.get_answer(PLATFORM_STATUS_BASE).await
    }
}
