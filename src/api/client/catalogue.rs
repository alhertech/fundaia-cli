use super::*;

pub struct DeployLinkRequest<'a> {
    pub template: Option<&'a str>,
    pub repository: Option<&'a str>,
    pub branch: Option<&'a str>,
    pub root_directory: Option<&'a str>,
    pub name: Option<&'a str>,
    pub theme: &'a str,
}

impl ApiClient {
    pub async fn catalogue_entry(&self, key: &str) -> Result<Answer<CatalogueEntryPage>> {
        self.get_answer(&format!(
            "/api/infra/catalogue/templates/{}",
            utf8_percent_encode(key, NON_ALPHANUMERIC)
        ))
        .await
    }

    pub async fn deploy_link(
        &self,
        request: &DeployLinkRequest<'_>,
    ) -> Result<Answer<DeployLinkPlan>> {
        self.get_answer(&format!(
            "/api/infra/deploy-links?{}",
            deploy_link_query(request)
        ))
        .await
    }
}

pub fn deploy_link_query(request: &DeployLinkRequest<'_>) -> String {
    [
        ("plantilla", request.template),
        ("repo", request.repository),
        ("rama", request.branch),
        ("carpeta", request.root_directory),
        ("nombre", request.name),
        ("tema", Some(request.theme)),
    ]
    .into_iter()
    .filter_map(|(key, value)| {
        value
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| format!("{key}={}", utf8_percent_encode(value, NON_ALPHANUMERIC)))
    })
    .collect::<Vec<_>>()
    .join("&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request<'a>(
        template: Option<&'a str>,
        repository: Option<&'a str>,
    ) -> DeployLinkRequest<'a> {
        DeployLinkRequest {
            template,
            repository,
            branch: None,
            root_directory: None,
            name: None,
            theme: "oscuro",
        }
    }

    #[test]
    fn it_should_ask_for_a_template_by_its_spanish_parameter() {
        assert_eq!(
            deploy_link_query(&request(Some("ghost"), None)),
            "plantilla=ghost&tema=oscuro"
        );
    }

    #[test]
    fn it_should_encode_the_slash_of_a_repository() {
        assert_eq!(
            deploy_link_query(&request(None, Some("pepito/tienda"))),
            "repo=pepito%2Ftienda&tema=oscuro"
        );
    }

    #[test]
    fn it_should_send_the_branch_and_folder_of_a_repository() {
        let mut asked = request(None, Some("pepito/tienda"));
        asked.branch = Some("produccion");
        asked.root_directory = Some("apps/web");
        assert_eq!(
            deploy_link_query(&asked),
            "repo=pepito%2Ftienda&rama=produccion&carpeta=apps%2Fweb&tema=oscuro"
        );
    }

    #[test]
    fn it_should_leave_out_a_name_that_is_only_spaces() {
        let mut asked = request(Some("ghost"), None);
        asked.name = Some("   ");
        assert_eq!(deploy_link_query(&asked), "plantilla=ghost&tema=oscuro");
    }
}
