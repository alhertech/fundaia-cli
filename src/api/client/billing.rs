use percent_encoding::AsciiSet;

use super::*;
use crate::api::models::billing::{
    CustomPlan, CustomPlanFields, CustomPlansPage, PlanCatalogue, WorkspaceBilling,
};

impl ApiClient {
    pub async fn plan_catalogue(&self) -> Result<Answer<PlanCatalogue>> {
        self.get_answer("/api/infra/plans").await
    }

    pub async fn workspace_billing(&self, workspace_id: &str) -> Result<Answer<WorkspaceBilling>> {
        self.get_answer(&format!("/api/infra/workspaces/{workspace_id}/billing"))
            .await
    }

    pub async fn custom_plans(&self) -> Result<Answer<CustomPlansPage>> {
        self.get_answer("/api/infra/custom-plans").await
    }

    pub async fn create_custom_plan(
        &self,
        fields: &CustomPlanFields,
    ) -> Result<Answer<CustomPlan>> {
        self.post_answer("/api/infra/custom-plans", fields).await
    }

    pub async fn update_custom_plan(
        &self,
        custom_plan_id: &str,
        fields: &CustomPlanFields,
    ) -> Result<Answer<CustomPlan>> {
        self.answer(
            Method::PATCH,
            &custom_plan_path(custom_plan_id),
            Some(fields),
        )
        .await
    }

    pub async fn renew_custom_plan(&self, custom_plan_id: &str) -> Result<Answer<CustomPlan>> {
        self.answer(
            Method::POST,
            &format!("{}/renewal", custom_plan_path(custom_plan_id)),
            None::<&()>,
        )
        .await
    }

    pub async fn archive_custom_plan(
        &self,
        custom_plan_id: &str,
    ) -> Result<Option<Answer<CustomPlan>>> {
        let path = custom_plan_path(custom_plan_id);
        let response = self
            .request(Method::DELETE, &path, None::<&()>)
            .send()
            .await?;
        let text = Self::check(response).await?;
        if text.trim().is_empty() {
            return Ok(None);
        }
        let raw: serde_json::Value = serde_json::from_str(&text)
            .with_context(|| format!("could not read the answer from {path}"))?;
        decoded(raw, &path).map(Some)
    }
}

const SEGMENT: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

fn custom_plan_path(custom_plan_id: &str) -> String {
    format!(
        "/api/infra/custom-plans/{}",
        utf8_percent_encode(custom_plan_id, SEGMENT)
    )
}
