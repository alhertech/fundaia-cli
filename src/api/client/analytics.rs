use super::*;
use crate::api::models::site::{SiteAnalytics, SiteExclusionAnswer};

impl ApiClient {
    pub async fn service_analytics(
        &self,
        project_id: &str,
        service_id: &str,
        range: &str,
    ) -> Result<Answer<ServiceAnalytics>> {
        self.get_answer(&format!(
            "/api/infra/projects/{project_id}/services/{}/analytics?range={}{}",
            escaped(service_id),
            escaped(range),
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
            escaped(range),
            self.environment_query('&')
        ))
        .await
    }

    pub async fn site_analytics(&self, range: &str) -> Result<Answer<SiteAnalytics>> {
        self.get_answer(&format!(
            "/api/infra/site-analytics?range={}",
            escaped(range)
        ))
        .await
    }

    pub async fn exclude_from_site_analytics(
        &self,
        account: &str,
        confirm: &str,
    ) -> Result<Answer<SiteExclusionAnswer>> {
        self.post_answer(
            "/api/infra/site-analytics/exclusions",
            &serde_json::json!({ "account": account, "confirm": confirm }),
        )
        .await
    }
}
