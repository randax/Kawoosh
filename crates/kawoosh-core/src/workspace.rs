use serde::Deserialize;
use std::collections::HashMap;

use crate::auth::AuthConfig;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct WorkspaceConfig {
    pub name: String,
    pub schema_version: u32,
    #[serde(default)]
    pub variables: HashMap<String, String>,
    #[serde(default)]
    pub auth: Option<AuthConfig>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_minimal_workspace() {
        let yaml = "name: Test\nschema_version: 1\n";
        let config: WorkspaceConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.name, "Test");
        assert_eq!(config.schema_version, 1);
        assert!(config.variables.is_empty());
        assert!(config.auth.is_none());
    }

    #[test]
    fn test_parse_workspace_with_variables() {
        let yaml = r#"
name: My API
schema_version: 1
variables:
  base_url: "http://localhost:3000"
  api_version: "v1"
"#;
        let config: WorkspaceConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(config.name, "My API");
        assert_eq!(config.variables.len(), 2);
        assert_eq!(config.variables["base_url"], "http://localhost:3000");
        assert_eq!(config.variables["api_version"], "v1");
    }

    #[test]
    fn test_parse_workspace_with_auth() {
        let yaml = r#"
name: My API
schema_version: 1
variables: {}
auth:
  type: bearer
  token_ref: "kawoosh:my-api:access_token"
"#;
        let config: WorkspaceConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(
            config.auth,
            Some(crate::auth::AuthConfig::Bearer {
                token_ref: "kawoosh:my-api:access_token".to_string(),
            })
        );
    }
}
