use serde::Deserialize;

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum AuthConfig {
    #[serde(rename = "basic")]
    Basic {
        username: String,
        password_ref: String,
    },
    #[serde(rename = "bearer")]
    Bearer {
        token_ref: String,
    },
    #[serde(rename = "api_key")]
    ApiKey {
        key_name: String,
        #[serde(rename = "in")]
        location: ApiKeyLocation,
        key_ref: String,
    },
    #[serde(rename = "oauth2")]
    OAuth2 {
        token_url: String,
        client_id: String,
        #[serde(default)]
        scopes: Vec<String>,
        grant_type: String,
        client_secret_ref: String,
        token_ref: String,
        refresh_token_ref: String,
    },
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ApiKeyLocation {
    Header,
    Query,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_basic_auth() {
        let yaml = r#"
type: basic
username: admin
password_ref: "kawoosh:myapi:password"
"#;
        let auth: AuthConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(
            auth,
            AuthConfig::Basic {
                username: "admin".to_string(),
                password_ref: "kawoosh:myapi:password".to_string(),
            }
        );
    }

    #[test]
    fn test_parse_bearer_auth() {
        let yaml = r#"
type: bearer
token_ref: "kawoosh:myapi:token"
"#;
        let auth: AuthConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(
            auth,
            AuthConfig::Bearer {
                token_ref: "kawoosh:myapi:token".to_string(),
            }
        );
    }

    #[test]
    fn test_parse_api_key_header() {
        let yaml = r#"
type: api_key
key_name: X-API-Key
in: header
key_ref: "kawoosh:myapi:apikey"
"#;
        let auth: AuthConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(
            auth,
            AuthConfig::ApiKey {
                key_name: "X-API-Key".to_string(),
                location: ApiKeyLocation::Header,
                key_ref: "kawoosh:myapi:apikey".to_string(),
            }
        );
    }

    #[test]
    fn test_parse_api_key_query() {
        let yaml = r#"
type: api_key
key_name: api_key
in: query
key_ref: "kawoosh:myapi:apikey"
"#;
        let auth: AuthConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(
            auth,
            AuthConfig::ApiKey {
                key_name: "api_key".to_string(),
                location: ApiKeyLocation::Query,
                key_ref: "kawoosh:myapi:apikey".to_string(),
            }
        );
    }

    #[test]
    fn test_parse_oauth2() {
        let yaml = r#"
type: oauth2
token_url: "https://auth.example.com/token"
client_id: my-client
scopes:
  - read
  - write
grant_type: authorization_code
client_secret_ref: "kawoosh:myapi:secret"
token_ref: "kawoosh:myapi:token"
refresh_token_ref: "kawoosh:myapi:refresh"
"#;
        let auth: AuthConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(
            auth,
            AuthConfig::OAuth2 {
                token_url: "https://auth.example.com/token".to_string(),
                client_id: "my-client".to_string(),
                scopes: vec!["read".to_string(), "write".to_string()],
                grant_type: "authorization_code".to_string(),
                client_secret_ref: "kawoosh:myapi:secret".to_string(),
                token_ref: "kawoosh:myapi:token".to_string(),
                refresh_token_ref: "kawoosh:myapi:refresh".to_string(),
            }
        );
    }

    #[test]
    fn test_parse_oauth2_no_scopes() {
        let yaml = r#"
type: oauth2
token_url: "https://auth.example.com/token"
client_id: my-client
grant_type: client_credentials
client_secret_ref: "kawoosh:myapi:secret"
token_ref: "kawoosh:myapi:token"
refresh_token_ref: "kawoosh:myapi:refresh"
"#;
        let auth: AuthConfig = serde_yaml::from_str(yaml).unwrap();
        match auth {
            AuthConfig::OAuth2 { scopes, .. } => assert!(scopes.is_empty()),
            _ => panic!("Expected OAuth2"),
        }
    }
}
