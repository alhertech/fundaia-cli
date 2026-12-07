use super::*;

impl ApiClient {
    pub async fn resolved_variables(
        &self,
        service_environment_id: &str,
    ) -> Result<ResolvedVariables> {
        self.get(&format!(
            "/api/infra/services/{service_environment_id}/variables/resolved"
        ))
        .await
    }

    pub async fn variables(&self, service_environment_id: &str) -> Result<Vec<Variable>> {
        Ok(self.variables_page(service_environment_id).await?.variables)
    }

    pub async fn variables_page(&self, service_environment_id: &str) -> Result<VariablesPage> {
        self.get(&format!(
            "/api/infra/services/{service_environment_id}/variables"
        ))
        .await
    }

    pub async fn set_variable(
        &self,
        service_environment_id: &str,
        key: &str,
        value: &str,
        secret: bool,
        sealed: bool,
    ) -> Result<()> {
        let _: serde_json::Value = self
            .put(
                &self.released(&format!(
                    "/api/infra/services/{service_environment_id}/variables"
                )),
                &serde_json::json!({
                    "key": key,
                    "value": value,
                    "secret": secret,
                    "sealed": sealed,
                }),
            )
            .await?;
        Ok(())
    }

    pub async fn seal_variable(&self, variable_id: &str) -> Result<()> {
        let _: serde_json::Value = self
            .post_empty(&self.released(&format!("/api/infra/variables/{variable_id}/seal")))
            .await?;
        Ok(())
    }

    pub async fn remove_variable(&self, variable_id: &str) -> Result<()> {
        self.delete(&self.released(&format!("/api/infra/variables/{variable_id}")))
            .await
    }

    pub async fn reveal_variable(&self, variable_id: &str) -> Result<String> {
        Ok(self
            .post_empty::<RevealedVariable>(&format!("/api/infra/variables/{variable_id}/reveal"))
            .await?
            .value)
    }

    pub async fn import_variables(
        &self,
        service_environment_id: &str,
        variables: &[VariableDraft],
    ) -> Result<u32> {
        let imported: ImportedVariables = self
            .post(
                &self.released(&format!(
                    "/api/infra/services/{service_environment_id}/variables/import"
                )),
                &serde_json::json!({ "variables": variables }),
            )
            .await?;

        Ok(match imported.imported {
            0 => variables.len() as u32,
            counted => counted,
        })
    }
}
