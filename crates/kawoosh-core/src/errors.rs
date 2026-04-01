use thiserror::Error;

#[derive(Debug, Error)]
pub enum KawooshError {
    #[error("Failed to parse YAML: {0}")]
    YamlParse(#[from] serde_yaml::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Workspace not found: no kawoosh.yaml in {0}")]
    WorkspaceNotFound(String),

    #[error("Variable not found: {0}")]
    VariableNotFound(String),

    #[error("Invalid request: {0}")]
    InvalidRequest(String),

    #[error("HTTP error: {0}")]
    HttpError(String),

    #[error("Secret not found: {0}. Run `kawoosh auth setup` to configure credentials.")]
    SecretNotFound(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_workspace_not_found_display() {
        let err = KawooshError::WorkspaceNotFound("/some/path".to_string());
        assert_eq!(
            err.to_string(),
            "Workspace not found: no kawoosh.yaml in /some/path"
        );
    }

    #[test]
    fn test_variable_not_found_display() {
        let err = KawooshError::VariableNotFound("base_url".to_string());
        assert_eq!(err.to_string(), "Variable not found: base_url");
    }

    #[test]
    fn test_invalid_request_display() {
        let err = KawooshError::InvalidRequest("missing method".to_string());
        assert_eq!(err.to_string(), "Invalid request: missing method");
    }

    #[test]
    fn test_http_error_display() {
        let err = KawooshError::HttpError("connection refused".to_string());
        assert_eq!(err.to_string(), "HTTP error: connection refused");
    }

    #[test]
    fn test_secret_not_found_display() {
        let err = KawooshError::SecretNotFound("kawoosh:myapi:token".to_string());
        assert!(err.to_string().contains("kawoosh:myapi:token"));
        assert!(err.to_string().contains("kawoosh auth setup"));
    }
}
