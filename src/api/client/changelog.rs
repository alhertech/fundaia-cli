use super::*;

impl ApiClient {
    pub async fn platform_changelog(&self, path: &str) -> Result<Answer<PlatformChangelog>> {
        self.get_answer(path).await
    }
}
