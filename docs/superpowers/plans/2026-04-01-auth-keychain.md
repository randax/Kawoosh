# Kawoosh Auth & Keychain Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a keychain abstraction for secret storage and auth resolution — given an `AuthConfig` + secrets from the keychain, produce the correct HTTP headers or query params. Covers Basic, Bearer, and API Key auth. OAuth2 is deferred to Plan 8.

**Architecture:** A `SecretStore` trait abstracts keychain access (with `InMemorySecretStore` for testing). `resolve_auth()` takes an `AuthConfig` + `SecretStore` and returns the resolved credential. `effective_auth()` implements the cascade (request > collection > workspace). `apply_auth_to_request()` injects credentials into a request before sending.

**Tech Stack:** base64 0.22 (for Basic auth encoding)

---

## File Structure

```
crates/kawoosh-core/
  Cargo.toml                    # modified: add base64
  src/
    lib.rs                      # modified: add new modules
    errors.rs                   # modified: add SecretNotFound variant
    keychain.rs                 # new: SecretStore trait, InMemorySecretStore
    auth_resolve.rs             # new: resolve_auth, effective_auth, apply_auth_to_request
  tests/
    auth_integration.rs         # new: full pipeline with auth
```

---

### Task 1: SecretStore trait and InMemorySecretStore

**Files:**
- Modify: `crates/kawoosh-core/Cargo.toml`
- Modify: `crates/kawoosh-core/src/errors.rs`
- Create: `crates/kawoosh-core/src/keychain.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Add base64 dependency to `crates/kawoosh-core/Cargo.toml`**

Add to `[dependencies]`:
```toml
base64 = "0.22"
```

- [ ] **Step 2: Add SecretNotFound error variant**

Add to `crates/kawoosh-core/src/errors.rs` after the `HttpError` variant:

```rust
    #[error("Secret not found: {0}. Run `kawoosh auth setup` to configure credentials.")]
    SecretNotFound(String),
```

Add test to the existing test module:

```rust
    #[test]
    fn test_secret_not_found_display() {
        let err = KawooshError::SecretNotFound("kawoosh:myapi:token".to_string());
        assert!(err.to_string().contains("kawoosh:myapi:token"));
        assert!(err.to_string().contains("kawoosh auth setup"));
    }
```

- [ ] **Step 3: Write failing tests for SecretStore**

Create `crates/kawoosh-core/src/keychain.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_get_existing_secret() {
        let store = InMemorySecretStore::new(HashMap::from([(
            "kawoosh:myapi:token".to_string(),
            "secret123".to_string(),
        )]));
        let val = store.get("kawoosh:myapi:token").unwrap();
        assert_eq!(val, Some("secret123".to_string()));
    }

    #[test]
    fn test_get_missing_secret() {
        let store = InMemorySecretStore::new(HashMap::new());
        let val = store.get("nonexistent").unwrap();
        assert_eq!(val, None);
    }

    #[test]
    fn test_set_and_get() {
        let store = InMemorySecretStore::new(HashMap::new());
        store.set("key", "value").unwrap();
        assert_eq!(store.get("key").unwrap(), Some("value".to_string()));
    }

    #[test]
    fn test_delete() {
        let store = InMemorySecretStore::new(HashMap::from([(
            "key".to_string(),
            "value".to_string(),
        )]));
        store.delete("key").unwrap();
        assert_eq!(store.get("key").unwrap(), None);
    }
}
```

- [ ] **Step 4: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `InMemorySecretStore` not defined

- [ ] **Step 5: Implement SecretStore trait and InMemorySecretStore**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/keychain.rs`:

```rust
use std::collections::HashMap;
use std::sync::RwLock;

use crate::errors::KawooshError;

pub trait SecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, KawooshError>;
    fn set(&self, key: &str, value: &str) -> Result<(), KawooshError>;
    fn delete(&self, key: &str) -> Result<(), KawooshError>;
}

pub struct InMemorySecretStore {
    secrets: RwLock<HashMap<String, String>>,
}

impl InMemorySecretStore {
    pub fn new(initial: HashMap<String, String>) -> Self {
        Self {
            secrets: RwLock::new(initial),
        }
    }
}

impl SecretStore for InMemorySecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, KawooshError> {
        let store = self.secrets.read().unwrap();
        Ok(store.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), KawooshError> {
        let mut store = self.secrets.write().unwrap();
        store.insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), KawooshError> {
        let mut store = self.secrets.write().unwrap();
        store.remove(key);
        Ok(())
    }
}
```

- [ ] **Step 6: Register module in lib.rs**

Add `pub mod keychain;` to `crates/kawoosh-core/src/lib.rs` in alphabetical order (between `http` and `loader`).

- [ ] **Step 7: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 73 tests pass (68 previous + 1 error + 4 keychain)

- [ ] **Step 8: Commit**

```bash
git add crates/kawoosh-core/Cargo.toml crates/kawoosh-core/src/errors.rs crates/kawoosh-core/src/keychain.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add SecretStore trait and InMemorySecretStore for keychain abstraction"
```

---

### Task 2: Auth resolution

**Files:**
- Create: `crates/kawoosh-core/src/auth_resolve.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/auth_resolve.rs`:

```rust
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
                // base64("admin:secret") = "YWRtaW46c2VjcmV0"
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `resolve_auth` not defined

- [ ] **Step 3: Implement auth resolution**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/auth_resolve.rs`:

```rust
use std::collections::HashMap;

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
```

- [ ] **Step 4: Register module in lib.rs**

Add `pub mod auth_resolve;` to `crates/kawoosh-core/src/lib.rs` in alphabetical order (between `auth` and `collection`).

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 85 tests pass (73 previous + 12 auth_resolve)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/auth_resolve.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add auth resolution — Basic/Bearer/API Key with cascade and request injection"
```

---

### Task 3: Auth integration test

**Files:**
- Create: `crates/kawoosh-core/tests/auth_integration.rs`

End-to-end: parse a workspace with auth config, resolve auth from keychain, apply to request, send to mock server, verify the auth header arrived.

- [ ] **Step 1: Write integration test**

Create `crates/kawoosh-core/tests/auth_integration.rs`:

```rust
use std::collections::HashMap;

use kawoosh_core::auth::AuthConfig;
use kawoosh_core::auth_resolve::{
    apply_auth_to_request, effective_auth, resolve_auth,
};
use kawoosh_core::http::HttpClient;
use kawoosh_core::keychain::InMemorySecretStore;
use kawoosh_core::request::Request;
use kawoosh_core::resolve::resolve_rest_request;
use kawoosh_core::variables::VariableResolver;
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn test_bearer_auth_full_pipeline() {
    // Parse request YAML (with workspace-level auth)
    let yaml = r#"
name: Get Users
method: GET
url: "{{base_url}}/users"
"#;
    let mut request = match Request::from_yaml(yaml).unwrap() {
        Request::Rest(r) => r,
        _ => panic!("Expected REST"),
    };

    // Workspace auth config
    let ws_auth = AuthConfig::Bearer {
        token_ref: "kawoosh:myapi:token".to_string(),
    };

    // Keychain with the secret
    let store = InMemorySecretStore::new(HashMap::from([(
        "kawoosh:myapi:token".to_string(),
        "live-token-xyz".to_string(),
    )]));

    // Mock server expects Bearer auth
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .and(header("Authorization", "Bearer live-token-xyz"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"users": ["alice"]})),
        )
        .mount(&server)
        .await;

    // Resolve variables
    let mut vars = HashMap::new();
    vars.insert("base_url".to_string(), server.uri());
    let resolver = VariableResolver::new(&vars, None);
    request = resolve_rest_request(&request, &resolver).unwrap();

    // Resolve and apply auth (cascade: no request auth, no collection auth, workspace auth wins)
    let auth = effective_auth(None, None, Some(&ws_auth)).unwrap();
    let resolved_auth = resolve_auth(auth, &store).unwrap();
    apply_auth_to_request(&mut request, &resolved_auth);

    // Send
    let client = HttpClient::new();
    let response = client.send_rest(&request).await.unwrap();
    assert_eq!(response.status, 200);
}

#[tokio::test]
async fn test_api_key_query_param_auth() {
    let yaml = r#"
name: Search
method: GET
url: "{{base_url}}/search?q=test"
"#;
    let mut request = match Request::from_yaml(yaml).unwrap() {
        Request::Rest(r) => r,
        _ => panic!("Expected REST"),
    };

    let collection_auth = AuthConfig::ApiKey {
        key_name: "api_key".to_string(),
        location: kawoosh_core::auth::ApiKeyLocation::Query,
        key_ref: "kawoosh:myapi:apikey".to_string(),
    };

    let store = InMemorySecretStore::new(HashMap::from([(
        "kawoosh:myapi:apikey".to_string(),
        "key-abc-123".to_string(),
    )]));

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/search"))
        .and(query_param("api_key", "key-abc-123"))
        .and(query_param("q", "test"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;

    let mut vars = HashMap::new();
    vars.insert("base_url".to_string(), server.uri());
    let resolver = VariableResolver::new(&vars, None);
    request = resolve_rest_request(&request, &resolver).unwrap();

    // Collection auth wins over workspace (no request-level auth)
    let auth =
        effective_auth(None, Some(&collection_auth), None).unwrap();
    let resolved_auth = resolve_auth(auth, &store).unwrap();
    apply_auth_to_request(&mut request, &resolved_auth);

    let client = HttpClient::new();
    let response = client.send_rest(&request).await.unwrap();
    assert_eq!(response.status, 200);
}

#[tokio::test]
async fn test_request_auth_overrides_workspace() {
    let yaml = r#"
name: Admin Action
method: POST
url: "{{base_url}}/admin"
"#;
    let mut request = match Request::from_yaml(yaml).unwrap() {
        Request::Rest(r) => r,
        _ => panic!("Expected REST"),
    };

    let ws_auth = AuthConfig::Bearer {
        token_ref: "kawoosh:myapi:regular".to_string(),
    };
    let req_auth = AuthConfig::Bearer {
        token_ref: "kawoosh:myapi:admin".to_string(),
    };

    let store = InMemorySecretStore::new(HashMap::from([
        ("kawoosh:myapi:regular".to_string(), "regular-token".to_string()),
        ("kawoosh:myapi:admin".to_string(), "admin-token".to_string()),
    ]));

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/admin"))
        .and(header("Authorization", "Bearer admin-token"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;

    let mut vars = HashMap::new();
    vars.insert("base_url".to_string(), server.uri());
    let resolver = VariableResolver::new(&vars, None);
    request = resolve_rest_request(&request, &resolver).unwrap();

    // Request auth overrides workspace
    let auth =
        effective_auth(Some(&req_auth), None, Some(&ws_auth)).unwrap();
    let resolved_auth = resolve_auth(auth, &store).unwrap();
    apply_auth_to_request(&mut request, &resolved_auth);

    let client = HttpClient::new();
    let response = client.send_rest(&request).await.unwrap();
    assert_eq!(response.status, 200);
}
```

- [ ] **Step 2: Run tests**

Run: `cargo test -p kawoosh-core --test auth_integration`
Expected: 3 tests pass

Run: `cargo test -p kawoosh-core`
Expected: 88 tests pass (85 unit + 3 auth_integration)

- [ ] **Step 3: Commit**

```bash
git add crates/kawoosh-core/tests/auth_integration.rs
git commit -m "test: add auth integration tests — bearer, API key query, cascade override"
```
