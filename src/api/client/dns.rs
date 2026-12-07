use percent_encoding::AsciiSet;

use super::*;
use crate::api::models::dns::{
    AutomatedDomain, DnsConnection, DnsConnectionsPage, DnsDetection, DnsProviders,
};

const ID_SEGMENT: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'_');

pub fn id_segment(id: &str) -> String {
    utf8_percent_encode(id, ID_SEGMENT).to_string()
}

pub fn detection_path(host: &str) -> String {
    format!(
        "/api/infra/dns/detect?host={}",
        utf8_percent_encode(host, NON_ALPHANUMERIC)
    )
}

impl ApiClient {
    pub async fn dns_providers(&self) -> Result<Answer<DnsProviders>> {
        self.get_answer("/api/infra/dns/providers").await
    }

    pub async fn detect_dns(&self, host: &str) -> Result<Answer<DnsDetection>> {
        self.get_answer(&detection_path(host)).await
    }

    pub async fn dns_connections(&self) -> Result<Answer<DnsConnectionsPage>> {
        self.get_answer("/api/infra/dns/connections").await
    }

    pub async fn connect_dns_with_token(
        &self,
        provider: &str,
        token: &str,
    ) -> Result<Answer<DnsConnection>> {
        self.post_answer(
            "/api/infra/dns/connections",
            &serde_json::json!({ "provider": provider, "token": token }),
        )
        .await
        .map_err(refused_token)
    }

    pub async fn disconnect_dns(&self, connection_id: &str) -> Result<()> {
        self.delete(&format!(
            "/api/infra/dns/connections/{}",
            id_segment(connection_id)
        ))
        .await
    }

    pub async fn automate_domain_dns(
        &self,
        domain_id: &str,
        replace: bool,
    ) -> Result<Answer<AutomatedDomain>> {
        self.post_answer(
            &format!("/api/infra/domains/{}/dns/automate", id_segment(domain_id)),
            &serde_json::json!({ "replace": replace }),
        )
        .await
    }
}

fn refused_token(error: anyhow::Error) -> anyhow::Error {
    match error.downcast_ref::<ApiError>() {
        Some(api) if api.status == StatusCode::UNPROCESSABLE_ENTITY => {
            Refused::invalid(api.message.clone()).into()
        }
        _ => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_should_keep_an_id_as_it_is() {
        assert_eq!(id_segment("dnc_a1-b2"), "dnc_a1-b2");
    }

    #[test]
    fn it_should_not_let_an_id_climb_out_of_its_path() {
        assert_eq!(id_segment("../../projects"), "%2E%2E%2F%2E%2E%2Fprojects");
    }

    #[test]
    fn it_should_escape_the_host_it_asks_about() {
        assert_eq!(
            detection_path("app.example.test&x=1"),
            "/api/infra/dns/detect?host=app%2Eexample%2Etest%26x%3D1"
        );
    }

    #[test]
    fn it_should_read_a_refused_token_as_arguments_to_change() {
        let refused = refused_token(
            ApiError {
                status: StatusCode::UNPROCESSABLE_ENTITY,
                code: "unprocessable".to_owned(),
                message: "El token no puede listar zonas".to_owned(),
            }
            .into(),
        );
        assert_eq!(crate::exit::classify(&refused).code(), 4);
    }
}
