use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;

use crate::auth::{ApiKeyLocation, AuthConfig};
use crate::errors::KawooshError;
use crate::keychain::SecretStore;
use crate::request::RestRequest;

#[derive(Debug, Clone, PartialEq)]
pub enum ResolvedAuth {
    Header { name: String, value: String },
    QueryParam { name: String, value: String },
}

pub fn resolve_auth(
    auth: &AuthConfig,
    store: &dyn SecretStore,
) -> Result<ResolvedAuth, KawooshError> {
    match auth {
        AuthConfig::Basic {
            username,
            password_ref,
        } => {
            let password = store
                .get(password_ref)?
                .ok_or_else(|| {
                    KawooshError::SecretNotFound(password_ref.clone())
                })?;
            let encoded =
                BASE64.encode(format!("{}:{}", username, password));
            Ok(ResolvedAuth::Header {
                name: "Authorization".to_string(),
                value: format!("Basic {}", encoded),
            })
        }
        AuthConfig::Bearer { token_ref } => {
            let token = store.get(token_ref)?.ok_or_else(|| {
                KawooshError::SecretNotFound(token_ref.clone())
            })?;
            Ok(ResolvedAuth::Header {
                name: "Authorization".to_string(),
                value: format!("Bearer {}", token),
            })
        }
        AuthConfig::ApiKey {
            key_name,
            location,
            key_ref,
        } => {
            let value = store.get(key_ref)?.ok_or_else(|| {
                KawooshError::SecretNotFound(key_ref.clone())
            })?;
            match location {
                ApiKeyLocation::Header => Ok(ResolvedAuth::Header {
                    name: key_name.clone(),
                    value,
                }),
                ApiKeyLocation::Query => Ok(ResolvedAuth::QueryParam {
                    name: key_name.clone(),
                    value,
                }),
            }
        }
        AuthConfig::OAuth2 { .. } => {
            Err(KawooshError::InvalidRequest(
                "OAuth2 not yet implemented".to_string(),
            ))
        }
    }
}

pub fn effective_auth<'a>(
    request_auth: Option<&'a AuthConfig>,
    collection_auth: Option<&'a AuthConfig>,
    workspace_auth: Option<&'a AuthConfig>,
) -> Option<&'a AuthConfig> {
    request_auth.or(collection_auth).or(workspace_auth)
}

pub fn apply_auth_to_request(
    request: &mut RestRequest,
    resolved: &ResolvedAuth,
) {
    match resolved {
        ResolvedAuth::Header { name, value } => {
            request.headers.insert(name.clone(), value.clone());
        }
        ResolvedAuth::QueryParam { name, value } => {
            let sep = if request.url.contains('?') {
                "&"
            } else {
                "?"
            };
            request.url =
                format!("{}{}{}={}", request.url, sep, name, value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{ApiKeyLocation, AuthConfig};
    use crate::keychain::InMemorySecretStore;
    use std::collections::HashMap;

    fn store_with(secrets: &[(&str, &str)]) -> InMemorySecretStore {
        let map: HashMap<String, String> = secrets
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        InMemorySecretStore::new(map)
    }

    #[test]
    fn test_resolve_basic_auth() {
        let store = store_with(&[("kawoosh:api:pass", "secret")]);
        let auth = AuthConfig::Basic {
            username: "admin".to_string(),
            password_ref: "kawoosh:api:pass".to_string(),
        };
        let resolved = resolve_auth(&auth, &store).unwrap();
        match resolved {
            ResolvedAuth::Header { name, value } => {
                assert_eq!(name, "Authorization");
                assert_eq!(value, "Basic YWRtaW46c2VjcmV0");
            }
            _ => panic!("Expected header"),
        }
    }

    #[test]
    fn test_resolve_bearer_auth() {
        let store = store_with(&[("kawoosh:api:token", "mytoken123")]);
        let auth = AuthConfig::Bearer {
            token_ref: "kawoosh:api:token".to_string(),
        };
        let resolved = resolve_auth(&auth, &store).unwrap();
        match resolved {
            ResolvedAuth::Header { name, value } => {
                assert_eq!(name, "Authorization");
                assert_eq!(value, "Bearer mytoken123");
            }
            _ => panic!("Expected header"),
        }
    }

    #[test]
    fn test_resolve_api_key_header() {
        let store = store_with(&[("kawoosh:api:key", "abc-def-123")]);
        let auth = AuthConfig::ApiKey {
            key_name: "X-API-Key".to_string(),
            location: ApiKeyLocation::Header,
            key_ref: "kawoosh:api:key".to_string(),
        };
        let resolved = resolve_auth(&auth, &store).unwrap();
        match resolved {
            ResolvedAuth::Header { name, value } => {
                assert_eq!(name, "X-API-Key");
                assert_eq!(value, "abc-def-123");
            }
            _ => panic!("Expected header"),
        }
    }

    #[test]
    fn test_resolve_api_key_query() {
        let store = store_with(&[("kawoosh:api:key", "abc-def-123")]);
        let auth = AuthConfig::ApiKey {
            key_name: "api_key".to_string(),
            location: ApiKeyLocation::Query,
            key_ref: "kawoosh:api:key".to_string(),
        };
        let resolved = resolve_auth(&auth, &store).unwrap();
        match resolved {
            ResolvedAuth::QueryParam { name, value } => {
                assert_eq!(name, "api_key");
                assert_eq!(value, "abc-def-123");
            }
            _ => panic!("Expected query param"),
        }
    }

    #[test]
    fn test_resolve_missing_secret_errors() {
        let store = store_with(&[]);
        let auth = AuthConfig::Bearer {
            token_ref: "kawoosh:api:token".to_string(),
        };
        let result = resolve_auth(&auth, &store);
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("kawoosh:api:token"));
        assert!(err.contains("kawoosh auth setup"));
    }

    #[test]
    fn test_effective_auth_request_wins() {
        let req_auth = AuthConfig::Bearer {
            token_ref: "req".to_string(),
        };
        let col_auth = AuthConfig::Bearer {
            token_ref: "col".to_string(),
        };
        let ws_auth = AuthConfig::Bearer {
            token_ref: "ws".to_string(),
        };
        let effective =
            effective_auth(Some(&req_auth), Some(&col_auth), Some(&ws_auth));
        match effective.unwrap() {
            AuthConfig::Bearer { token_ref } => assert_eq!(token_ref, "req"),
            _ => panic!("Expected bearer"),
        }
    }

    #[test]
    fn test_effective_auth_collection_when_no_request() {
        let col_auth = AuthConfig::Bearer {
            token_ref: "col".to_string(),
        };
        let ws_auth = AuthConfig::Bearer {
            token_ref: "ws".to_string(),
        };
        let effective = effective_auth(None, Some(&col_auth), Some(&ws_auth));
        match effective.unwrap() {
            AuthConfig::Bearer { token_ref } => assert_eq!(token_ref, "col"),
            _ => panic!("Expected bearer"),
        }
    }

    #[test]
    fn test_effective_auth_workspace_fallback() {
        let ws_auth = AuthConfig::Bearer {
            token_ref: "ws".to_string(),
        };
        let effective = effective_auth(None, None, Some(&ws_auth));
        match effective.unwrap() {
            AuthConfig::Bearer { token_ref } => assert_eq!(token_ref, "ws"),
            _ => panic!("Expected bearer"),
        }
    }

    #[test]
    fn test_effective_auth_none() {
        let effective = effective_auth(None, None, None);
        assert!(effective.is_none());
    }

    #[test]
    fn test_apply_auth_header() {
        let mut req = RestRequest {
            name: "test".to_string(),
            method: "GET".to_string(),
            url: "http://example.com/api".to_string(),
            headers: HashMap::new(),
            body: None,
            auth: None,
            after_response: None,
        };
        let resolved = ResolvedAuth::Header {
            name: "Authorization".to_string(),
            value: "Bearer token".to_string(),
        };
        apply_auth_to_request(&mut req, &resolved);
        assert_eq!(req.headers["Authorization"], "Bearer token");
    }

    #[test]
    fn test_apply_auth_query_param() {
        let mut req = RestRequest {
            name: "test".to_string(),
            method: "GET".to_string(),
            url: "http://example.com/api".to_string(),
            headers: HashMap::new(),
            body: None,
            auth: None,
            after_response: None,
        };
        let resolved = ResolvedAuth::QueryParam {
            name: "api_key".to_string(),
            value: "abc123".to_string(),
        };
        apply_auth_to_request(&mut req, &resolved);
        assert_eq!(req.url, "http://example.com/api?api_key=abc123");
    }

    #[test]
    fn test_apply_auth_query_param_existing_query() {
        let mut req = RestRequest {
            name: "test".to_string(),
            method: "GET".to_string(),
            url: "http://example.com/api?page=1".to_string(),
            headers: HashMap::new(),
            body: None,
            auth: None,
            after_response: None,
        };
        let resolved = ResolvedAuth::QueryParam {
            name: "api_key".to_string(),
            value: "abc123".to_string(),
        };
        apply_auth_to_request(&mut req, &resolved);
        assert_eq!(
            req.url,
            "http://example.com/api?page=1&api_key=abc123"
        );
    }
}
