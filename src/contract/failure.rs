use serde::{Deserialize, Serialize};

pub const NOT_FOUND: &str = "not_found";
pub const VALIDATION_FAILED: &str = "validation_failed";
pub const UNAUTHORIZED: &str = "unauthorized";
pub const FORBIDDEN: &str = "forbidden";
pub const SECOND_FACTOR_REQUIRED: &str = "second_factor_required";
pub const CONFLICT: &str = "conflict";
pub const DEPLOY_FROZEN: &str = "deploy_frozen";
pub const RATE_LIMITED: &str = "rate_limited";
pub const EXTERNAL_SERVICE_FAILED: &str = "external_service_failed";
pub const INTERNAL_ERROR: &str = "internal_error";

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FailureBody {
    pub error: Option<String>,
    pub message: Option<String>,
}

impl FailureBody {
    pub fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            error: Some(code.to_owned()),
            message: Some(message.into()),
        }
    }
}
