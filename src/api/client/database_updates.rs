use super::*;
use crate::api::models::database_updates::{DatabaseUpdates, Upgrade, UpgradeTarget};

impl ApiClient {
    pub async fn database_updates(
        &self,
        service_environment_id: &str,
    ) -> Result<Answer<DatabaseUpdates>> {
        self.get_answer(&updates_path(service_environment_id)).await
    }

    pub async fn check_database_updates(
        &self,
        service_environment_id: &str,
    ) -> Result<Answer<DatabaseUpdates>> {
        self.post_answer(
            &format!("{}/check", updates_path(service_environment_id)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn start_database_upgrade(
        &self,
        service_environment_id: &str,
        target: UpgradeTarget,
    ) -> Result<Answer<Upgrade>> {
        self.post_answer(
            &self.released(&updates_path(service_environment_id)),
            &target,
        )
        .await
    }

    pub async fn enable_database_pooler(
        &self,
        service_environment_id: &str,
    ) -> Result<Answer<Upgrade>> {
        self.post_answer(
            &self.released(&pooler_path(service_environment_id)),
            &serde_json::json!({}),
        )
        .await
    }

    pub async fn database_upgrade(&self, upgrade_id: &str) -> Result<Answer<Upgrade>> {
        self.get_answer(&upgrade_path(upgrade_id)).await
    }

    pub async fn rollback_database_upgrade(&self, upgrade_id: &str) -> Result<Answer<Upgrade>> {
        self.post_answer(
            &self.released(&rollback_path(upgrade_id)),
            &serde_json::json!({}),
        )
        .await
    }
}

fn updates_path(service_environment_id: &str) -> String {
    format!("/api/infra/services/{service_environment_id}/database-updates")
}

fn pooler_path(service_environment_id: &str) -> String {
    format!("/api/infra/services/{service_environment_id}/database-pooler")
}

fn upgrade_path(upgrade_id: &str) -> String {
    format!("/api/infra/database-upgrades/{upgrade_id}")
}

fn rollback_path(upgrade_id: &str) -> String {
    format!("{}/rollback", upgrade_path(upgrade_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client() -> ApiClient {
        let _ = rustls::crypto::ring::default_provider().install_default();
        ApiClient::new("https://fundaia.example.test", None).unwrap()
    }

    #[test]
    fn it_should_roll_back_through_the_upgrade_s_own_route() {
        assert_eq!(
            client().released(&rollback_path("dbu_x")),
            "/api/infra/database-upgrades/dbu_x/rollback"
        );
    }

    #[test]
    fn it_should_carry_the_environment_typed_back_on_a_rollback() {
        assert_eq!(
            client()
                .with_release(Some("production"), false)
                .released(&rollback_path("dbu_x")),
            "/api/infra/database-upgrades/dbu_x/rollback?confirm=production"
        );
    }

    #[test]
    fn it_should_carry_the_environment_typed_back_when_an_upgrade_starts() {
        assert_eq!(
            client()
                .with_release(Some("production"), false)
                .released(&updates_path("sve_1")),
            "/api/infra/services/sve_1/database-updates?confirm=production"
        );
    }

    #[test]
    fn it_should_carry_the_environment_typed_back_when_the_pooler_is_enabled() {
        assert_eq!(
            client()
                .with_release(Some("production"), false)
                .released(&pooler_path("sve_1")),
            "/api/infra/services/sve_1/database-pooler?confirm=production"
        );
    }
}
