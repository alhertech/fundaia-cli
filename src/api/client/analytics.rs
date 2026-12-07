use super::*;

impl ApiClient {
    pub async fn service_analytics(
        &self,
        project_id: &str,
        service_id: &str,
        range: &str,
    ) -> Result<Answer<ServiceAnalytics>> {
        self.get_answer(&format!(
            "/api/infra/projects/{project_id}/services/{}/analytics?range={}{}",
            utf8_percent_encode(service_id, NON_ALPHANUMERIC),
            utf8_percent_encode(range, NON_ALPHANUMERIC),
            self.environment_query('&')
        ))
        .await
    }

    pub async fn project_analytics(
        &self,
        project_id: &str,
        range: &str,
    ) -> Result<Answer<ProjectAnalytics>> {
        self.get_answer(&format!(
            "/api/infra/projects/{project_id}/analytics?range={}{}",
            utf8_percent_encode(range, NON_ALPHANUMERIC),
            self.environment_query('&')
        ))
        .await
    }
}
