use clap::Args;

use crate::api::client::ApiClient;

#[derive(Args)]
pub struct ReleaseFlags {
    /// In a protected environment, its name typed back.
    #[arg(long, value_name = "ENTORNO")]
    pub confirm: Option<String>,

    /// Deploy even though the environment is frozen. The override is written
    /// in the project's history with your name.
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct ProtectedFlag {
    /// In a protected environment, its name typed back.
    #[arg(long, value_name = "ENTORNO")]
    pub confirm: Option<String>,
}

#[derive(Args)]
pub struct ProtectedEnvFlag {
    /// In a protected environment, its name typed back.
    #[arg(long = "confirm-env", value_name = "ENTORNO")]
    pub confirm_env: Option<String>,
}

impl ReleaseFlags {
    pub fn applied_to(&self, client: &ApiClient) -> ApiClient {
        client.with_release(self.confirm.as_deref(), self.force)
    }
}

impl ProtectedFlag {
    pub fn applied_to(&self, client: &ApiClient) -> ApiClient {
        client.with_release(self.confirm.as_deref(), false)
    }
}

impl ProtectedEnvFlag {
    pub fn applied_to(&self, client: &ApiClient) -> ApiClient {
        client.with_release(self.confirm_env.as_deref(), false)
    }
}

pub fn either(on: bool, off: bool) -> Option<bool> {
    if on {
        Some(true)
    } else if off {
        Some(false)
    } else {
        None
    }
}
