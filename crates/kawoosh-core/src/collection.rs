use serde::Deserialize;

use crate::auth::AuthConfig;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct CollectionConfig {
    pub name: String,
    #[serde(default)]
    pub auth: Option<AuthConfig>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{ApiKeyLocation, AuthConfig};

    #[test]
    fn test_parse_collection_with_auth() {
        let yaml = r#"
name: Users
auth:
  type: api_key
  key_name: "X-API-Key"
  in: header
  key_ref: "kawoosh:my-api:api_key"
"#;
        let col: CollectionConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(col.name, "Users");
        assert_eq!(
            col.auth,
            Some(AuthConfig::ApiKey {
                key_name: "X-API-Key".to_string(),
                location: ApiKeyLocation::Header,
                key_ref: "kawoosh:my-api:api_key".to_string(),
            })
        );
    }

    #[test]
    fn test_parse_collection_no_auth() {
        let yaml = "name: Public\n";
        let col: CollectionConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(col.name, "Public");
        assert!(col.auth.is_none());
    }
}
