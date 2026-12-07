use super::*;

impl ApiClient {
    pub async fn project_costs(&self, project_id: &str) -> Result<Answer<ProjectCosts>> {
        self.get_answer(&format!("/api/infra/projects/{project_id}/costs"))
            .await
    }

    pub async fn workspace_costs(&self, workspace_id: &str) -> Result<Answer<WorkspaceCosts>> {
        self.get_answer(&format!("/api/infra/workspaces/{workspace_id}/costs"))
            .await
    }

    pub async fn project_budget(&self, project_id: &str) -> Result<Answer<BudgetView>> {
        self.get_answer(&format!("/api/infra/projects/{project_id}/budget"))
            .await
    }

    pub async fn set_project_budget(
        &self,
        project_id: &str,
        change: &BudgetChange,
    ) -> Result<Answer<BudgetView>> {
        self.answer(
            Method::PUT,
            &format!("/api/infra/projects/{project_id}/budget"),
            Some(change),
        )
        .await
    }

    pub async fn project_savings(&self, project_id: &str) -> Result<Answer<SavingsPage>> {
        self.get_answer(&format!("/api/infra/projects/{project_id}/savings"))
            .await
    }

    pub async fn workspace_savings(&self, workspace_id: &str) -> Result<Answer<SavingsPage>> {
        self.get_answer(&format!("/api/infra/workspaces/{workspace_id}/savings"))
            .await
    }

    pub async fn apply_saving(
        &self,
        project_id: &str,
        saving_id: &str,
        application: &SavingApplication,
    ) -> Result<Answer<AppliedSaving>> {
        self.post_answer(
            &format!(
                "/api/infra/projects/{project_id}/savings/{}/apply",
                encode_segment(saving_id)
            ),
            application,
        )
        .await
    }

    pub async fn dismiss_saving(&self, project_id: &str, saving_id: &str) -> Result<()> {
        let path = format!(
            "/api/infra/projects/{project_id}/savings/{}/dismiss",
            encode_segment(saving_id)
        );
        let response = self
            .request(Method::POST, &path, Some(&serde_json::json!({})))
            .send()
            .await?;
        Self::check(response).await?;
        Ok(())
    }

    pub async fn digest_preview(&self, workspace_id: &str) -> Result<Answer<DigestPreview>> {
        self.get_answer(&format!(
            "/api/infra/workspaces/{workspace_id}/digest/preview"
        ))
        .await
    }

    pub async fn send_digest_to_me(&self, workspace_id: &str) -> Result<Answer<DigestSent>> {
        self.post_answer(
            &format!("/api/infra/workspaces/{workspace_id}/digest/send-to-me"),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn set_alert_preference(
        &self,
        workspace_id: &str,
        preference: &AlertPreference,
    ) -> Result<()> {
        let path = format!("/api/infra/workspaces/{workspace_id}/notifications");
        let response = self
            .request(Method::PUT, &path, Some(preference))
            .send()
            .await?;
        Self::check(response).await?;
        Ok(())
    }
}

fn encode_segment(segment: &str) -> String {
    segment
        .chars()
        .map(|character| match character {
            'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '.' | '~' => character.to_string(),
            other => format!("%{:02X}", other as u32),
        })
        .collect()
}
