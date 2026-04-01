# Kawoosh Core Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Set up the Cargo workspace and implement kawoosh-core: data models, YAML parsing, variable resolution, and workspace loading — the foundation every other component builds on.

**Architecture:** A Cargo workspace with three crates (kawoosh-core, kawoosh-cli, kawoosh-tui). This plan focuses on kawoosh-core: types for workspace configs, environments, collections, and requests; deserialization from YAML via serde; a `{{variable}}` resolution engine; and a loader that scans a directory tree into a full in-memory workspace.

**Tech Stack:** Rust 2021 edition, serde 1 + serde_yaml 0.9, thiserror 2, tempfile 3 (dev)

---

## Implementation Phases Overview

This is **Plan 1 of 10** for the Kawoosh project:

1. **Core Foundation** (this plan) — Cargo workspace, data models, YAML parsing, variable resolution, workspace loading
2. **HTTP & REST Engine** — reqwest-based HTTP client, REST execution, response model
3. **Auth & Keychain** — Keychain abstraction, Basic/Bearer/API Key auth header injection
4. **Extraction & Runner** — JSONPath extraction, assertions, collection runner
5. **CLI** — clap interface, `run`, `validate`, `auth setup` commands, output formatting
6. **GraphQL Engine** — GraphQL execution, schema introspection, auto-complete
7. **WebSocket Client** — Connection management, message send/receive
8. **OAuth2** — Full OAuth2 flow with refresh tokens
9. **TUI** — Ratatui workspace browser, request composer, response viewer
10. **Tauri + Svelte GUI** — Tauri scaffolding, IPC commands, Svelte frontend

---

## File Structure

```
kawoosh/
  Cargo.toml                          # workspace root
  crates/
    kawoosh-core/
      Cargo.toml
      src/
        lib.rs                        # public API re-exports
        errors.rs                     # KawooshError enum
        auth.rs                       # AuthConfig, ApiKeyLocation
        workspace.rs                  # WorkspaceConfig struct + serde
        environment.rs                # Environment struct + serde
        collection.rs                 # CollectionConfig struct + serde
        request.rs                    # Request enum (REST/GraphQL/WebSocket) + parsing
        variables.rs                  # VariableResolver
        loader.rs                     # Workspace loader (directory → in-memory)
    kawoosh-cli/
      Cargo.toml
      src/
        main.rs                       # stub
    kawoosh-tui/
      Cargo.toml
      src/
        main.rs                       # stub
```

---

### Task 1: Cargo workspace scaffolding

**Files:**
- Create: `Cargo.toml`
- Create: `crates/kawoosh-core/Cargo.toml`
- Create: `crates/kawoosh-core/src/lib.rs`
- Create: `crates/kawoosh-cli/Cargo.toml`
- Create: `crates/kawoosh-cli/src/main.rs`
- Create: `crates/kawoosh-tui/Cargo.toml`
- Create: `crates/kawoosh-tui/src/main.rs`

- [ ] **Step 1: Create directory structure**

```bash
mkdir -p crates/kawoosh-core/src
mkdir -p crates/kawoosh-cli/src
mkdir -p crates/kawoosh-tui/src
```

- [ ] **Step 2: Write root `Cargo.toml`**

```toml
[workspace]
members = [
    "crates/kawoosh-core",
    "crates/kawoosh-cli",
    "crates/kawoosh-tui",
]
resolver = "2"
```

- [ ] **Step 3: Write `crates/kawoosh-core/Cargo.toml`**

```toml
[package]
name = "kawoosh-core"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_yaml = "0.9"
thiserror = "2"

[dev-dependencies]
tempfile = "3"
```

- [ ] **Step 4: Write `crates/kawoosh-core/src/lib.rs`**

```rust
pub mod errors;
```

- [ ] **Step 5: Write `crates/kawoosh-core/src/errors.rs`**

```rust
// Placeholder — Task 2 fills this in via TDD
```

- [ ] **Step 6: Write `crates/kawoosh-cli/Cargo.toml`**

```toml
[package]
name = "kawoosh-cli"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "kawoosh"
path = "src/main.rs"

[dependencies]
kawoosh-core = { path = "../kawoosh-core" }
```

- [ ] **Step 7: Write `crates/kawoosh-cli/src/main.rs`**

```rust
fn main() {
    println!("kawoosh cli");
}
```

- [ ] **Step 8: Write `crates/kawoosh-tui/Cargo.toml`**

```toml
[package]
name = "kawoosh-tui"
version = "0.1.0"
edition = "2021"

[dependencies]
kawoosh-core = { path = "../kawoosh-core" }
```

- [ ] **Step 9: Write `crates/kawoosh-tui/src/main.rs`**

```rust
fn main() {
    println!("kawoosh tui");
}
```

- [ ] **Step 10: Build the workspace**

Run: `cargo build`
Expected: compiles with no errors

- [ ] **Step 11: Commit**

```bash
git add Cargo.toml crates/
git commit -m "feat: scaffold Cargo workspace with core, cli, and tui crates"
```

---

### Task 2: Error types

**Files:**
- Modify: `crates/kawoosh-core/src/errors.rs`

- [ ] **Step 1: Write failing test for error display**

Add to `crates/kawoosh-core/src/errors.rs`:

```rust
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
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `KawooshError` not defined

- [ ] **Step 3: Implement error types**

Replace the full contents of `crates/kawoosh-core/src/errors.rs` with:

```rust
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
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test -p kawoosh-core`
Expected: 3 tests pass

- [ ] **Step 5: Commit**

```bash
git add crates/kawoosh-core/src/errors.rs
git commit -m "feat: add KawooshError types with thiserror"
```

---

### Task 3: Auth config model

**Files:**
- Create: `crates/kawoosh-core/src/auth.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests for auth deserialization**

Create `crates/kawoosh-core/src/auth.rs`:

```rust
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `AuthConfig` not defined

- [ ] **Step 3: Implement auth types**

Add the structs above the `#[cfg(test)]` block in `crates/kawoosh-core/src/auth.rs`:

```rust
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
```

- [ ] **Step 4: Register module in lib.rs**

Update `crates/kawoosh-core/src/lib.rs`:

```rust
pub mod auth;
pub mod errors;
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 9 tests pass (3 error + 6 auth)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/auth.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add AuthConfig model with serde deserialization"
```

---

### Task 4: Workspace config parsing

**Files:**
- Create: `crates/kawoosh-core/src/workspace.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/workspace.rs`:

```rust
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `WorkspaceConfig` not defined

- [ ] **Step 3: Implement WorkspaceConfig**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/workspace.rs`:

```rust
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
```

- [ ] **Step 4: Register module in lib.rs**

Update `crates/kawoosh-core/src/lib.rs`:

```rust
pub mod auth;
pub mod errors;
pub mod workspace;
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 12 tests pass (3 error + 6 auth + 3 workspace)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/workspace.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add WorkspaceConfig model with YAML parsing"
```

---

### Task 5: Environment parsing

**Files:**
- Create: `crates/kawoosh-core/src/environment.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/environment.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_environment() {
        let yaml = r#"
name: Development
variables:
  base_url: "http://localhost:3000"
  debug: "true"
"#;
        let env: Environment = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(env.name, "Development");
        assert_eq!(env.variables.len(), 2);
        assert_eq!(env.variables["base_url"], "http://localhost:3000");
        assert_eq!(env.variables["debug"], "true");
    }

    #[test]
    fn test_parse_environment_no_variables() {
        let yaml = "name: Empty\n";
        let env: Environment = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(env.name, "Empty");
        assert!(env.variables.is_empty());
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `Environment` not defined

- [ ] **Step 3: Implement Environment**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/environment.rs`:

```rust
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Environment {
    pub name: String,
    #[serde(default)]
    pub variables: HashMap<String, String>,
}
```

- [ ] **Step 4: Register module in lib.rs**

Update `crates/kawoosh-core/src/lib.rs`:

```rust
pub mod auth;
pub mod environment;
pub mod errors;
pub mod workspace;
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 14 tests pass

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/environment.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add Environment model with YAML parsing"
```

---

### Task 6: Collection config parsing

**Files:**
- Create: `crates/kawoosh-core/src/collection.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/collection.rs`:

```rust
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `CollectionConfig` not defined

- [ ] **Step 3: Implement CollectionConfig**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/collection.rs`:

```rust
use serde::Deserialize;

use crate::auth::AuthConfig;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct CollectionConfig {
    pub name: String,
    #[serde(default)]
    pub auth: Option<AuthConfig>,
}
```

- [ ] **Step 4: Register module in lib.rs**

Update `crates/kawoosh-core/src/lib.rs`:

```rust
pub mod auth;
pub mod collection;
pub mod environment;
pub mod errors;
pub mod workspace;
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 16 tests pass

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/collection.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add CollectionConfig model with YAML parsing"
```

---

### Task 7: Request file parsing

**Files:**
- Create: `crates/kawoosh-core/src/request.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests for all three request types**

Create `crates/kawoosh-core/src/request.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_rest_get() {
        let yaml = r#"
name: List Users
method: GET
url: "{{base_url}}/api/users"
headers:
  Accept: application/json
"#;
        let req = Request::from_yaml(yaml).unwrap();
        match req {
            Request::Rest(r) => {
                assert_eq!(r.name, "List Users");
                assert_eq!(r.method, "GET");
                assert_eq!(r.url, "{{base_url}}/api/users");
                assert_eq!(r.headers["Accept"], "application/json");
                assert!(r.body.is_none());
            }
            _ => panic!("Expected REST request"),
        }
    }

    #[test]
    fn test_parse_rest_post_with_body() {
        let yaml = r#"
name: Create User
method: POST
url: "{{base_url}}/api/users"
headers:
  Content-Type: application/json
body:
  type: json
  content:
    name: "Jane Doe"
    email: "jane@example.com"
"#;
        let req = Request::from_yaml(yaml).unwrap();
        match req {
            Request::Rest(r) => {
                assert_eq!(r.name, "Create User");
                assert_eq!(r.method, "POST");
                let body = r.body.unwrap();
                assert_eq!(body.body_type, "json");
            }
            _ => panic!("Expected REST request"),
        }
    }

    #[test]
    fn test_parse_rest_with_after_response() {
        let yaml = r#"
name: Create User
method: POST
url: "{{base_url}}/api/users"
after_response:
  extract:
    user_id: "$.data.id"
  assert:
    status: 201
    body: "$.data.email == 'jane@example.com'"
"#;
        let req = Request::from_yaml(yaml).unwrap();
        match req {
            Request::Rest(r) => {
                let after = r.after_response.unwrap();
                assert_eq!(after.extract["user_id"], "$.data.id");
                let assertions = after.assert.unwrap();
                assert_eq!(assertions.status, Some(201));
                assert_eq!(
                    assertions.body,
                    Some("$.data.email == 'jane@example.com'".to_string())
                );
            }
            _ => panic!("Expected REST request"),
        }
    }

    #[test]
    fn test_parse_rest_method_uppercased() {
        let yaml = r#"
name: Test
method: post
url: "http://example.com"
"#;
        let req = Request::from_yaml(yaml).unwrap();
        match req {
            Request::Rest(r) => assert_eq!(r.method, "POST"),
            _ => panic!("Expected REST request"),
        }
    }

    #[test]
    fn test_parse_graphql() {
        let yaml = r#"
name: Get User
url: "{{base_url}}/graphql"
graphql:
  query: |
    query GetUser($id: ID!) {
      user(id: $id) { id name }
    }
  variables:
    id: "{{user_id}}"
"#;
        let req = Request::from_yaml(yaml).unwrap();
        match req {
            Request::GraphQl(r) => {
                assert_eq!(r.name, "Get User");
                assert_eq!(r.url, "{{base_url}}/graphql");
                assert!(r.query.contains("GetUser"));
                assert!(r.variables.contains_key("id"));
            }
            _ => panic!("Expected GraphQL request"),
        }
    }

    #[test]
    fn test_parse_graphql_no_variables() {
        let yaml = r#"
name: Introspect
url: "http://localhost/graphql"
graphql:
  query: "{ __schema { types { name } } }"
"#;
        let req = Request::from_yaml(yaml).unwrap();
        match req {
            Request::GraphQl(r) => {
                assert!(r.variables.is_empty());
            }
            _ => panic!("Expected GraphQL request"),
        }
    }

    #[test]
    fn test_parse_websocket() {
        let yaml = r#"
name: Live Feed
type: websocket
url: "ws://{{base_url}}/feed"
headers:
  Authorization: "Bearer {{access_token}}"
"#;
        let req = Request::from_yaml(yaml).unwrap();
        match req {
            Request::WebSocket(r) => {
                assert_eq!(r.name, "Live Feed");
                assert_eq!(r.url, "ws://{{base_url}}/feed");
                assert_eq!(
                    r.headers["Authorization"],
                    "Bearer {{access_token}}"
                );
            }
            _ => panic!("Expected WebSocket request"),
        }
    }

    #[test]
    fn test_parse_rest_missing_method_errors() {
        let yaml = r#"
name: Bad Request
url: "http://example.com"
"#;
        let result = Request::from_yaml(yaml);
        assert!(result.is_err());
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("REST request requires a method"));
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `Request` not defined

- [ ] **Step 3: Implement request types and parsing**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/request.rs`:

```rust
use serde::Deserialize;
use std::collections::HashMap;

use crate::auth::AuthConfig;
use crate::errors::KawooshError;

// --- Public types ---

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    Rest(RestRequest),
    GraphQl(GraphQlRequest),
    WebSocket(WebSocketRequest),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RestRequest {
    pub name: String,
    pub method: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: Option<RequestBody>,
    pub auth: Option<AuthConfig>,
    pub after_response: Option<AfterResponse>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphQlRequest {
    pub name: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub query: String,
    pub variables: HashMap<String, serde_yaml::Value>,
    pub auth: Option<AuthConfig>,
    pub after_response: Option<AfterResponse>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WebSocketRequest {
    pub name: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub auth: Option<AuthConfig>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct RequestBody {
    #[serde(rename = "type")]
    pub body_type: String,
    pub content: serde_yaml::Value,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct AfterResponse {
    #[serde(default)]
    pub extract: HashMap<String, String>,
    #[serde(default)]
    pub assert: Option<AssertConfig>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct AssertConfig {
    pub status: Option<u16>,
    pub body: Option<String>,
}

// --- Internal deserialization ---

#[derive(Deserialize)]
struct RawRequest {
    name: String,
    #[serde(default)]
    method: Option<String>,
    url: String,
    #[serde(default)]
    headers: HashMap<String, String>,
    #[serde(default)]
    body: Option<RequestBody>,
    #[serde(default)]
    graphql: Option<GraphQlConfig>,
    #[serde(rename = "type", default)]
    request_type: Option<String>,
    #[serde(default)]
    auth: Option<AuthConfig>,
    #[serde(default)]
    after_response: Option<AfterResponse>,
}

#[derive(Deserialize)]
struct GraphQlConfig {
    query: String,
    #[serde(default)]
    variables: HashMap<String, serde_yaml::Value>,
}

impl Request {
    pub fn from_yaml(yaml: &str) -> Result<Self, KawooshError> {
        let raw: RawRequest = serde_yaml::from_str(yaml)?;

        if let Some(gql) = raw.graphql {
            return Ok(Request::GraphQl(GraphQlRequest {
                name: raw.name,
                url: raw.url,
                headers: raw.headers,
                query: gql.query,
                variables: gql.variables,
                auth: raw.auth,
                after_response: raw.after_response,
            }));
        }

        if raw.request_type.as_deref() == Some("websocket") {
            return Ok(Request::WebSocket(WebSocketRequest {
                name: raw.name,
                url: raw.url,
                headers: raw.headers,
                auth: raw.auth,
            }));
        }

        let method = raw.method.ok_or_else(|| {
            KawooshError::InvalidRequest(
                "REST request requires a method".to_string(),
            )
        })?;

        Ok(Request::Rest(RestRequest {
            name: raw.name,
            method: method.to_uppercase(),
            url: raw.url,
            headers: raw.headers,
            body: raw.body,
            auth: raw.auth,
            after_response: raw.after_response,
        }))
    }
}
```

- [ ] **Step 4: Register module in lib.rs**

Update `crates/kawoosh-core/src/lib.rs`:

```rust
pub mod auth;
pub mod collection;
pub mod environment;
pub mod errors;
pub mod request;
pub mod workspace;
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 24 tests pass (3 error + 6 auth + 3 workspace + 2 environment + 2 collection + 8 request)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/request.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add Request model with REST/GraphQL/WebSocket parsing"
```

---

### Task 8: Variable resolution engine

**Files:**
- Create: `crates/kawoosh-core/src/variables.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/variables.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn make_resolver(
        ws: &[(&str, &str)],
        env: Option<&[(&str, &str)]>,
    ) -> VariableResolver {
        let ws_vars: HashMap<String, String> =
            ws.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let env_vars: Option<HashMap<String, String>> =
            env.map(|e| e.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        VariableResolver::new(&ws_vars, env_vars.as_ref())
    }

    #[test]
    fn test_no_variables() {
        let r = make_resolver(&[], None);
        assert_eq!(r.resolve("hello world").unwrap(), "hello world");
    }

    #[test]
    fn test_single_variable() {
        let r = make_resolver(&[("name", "kawoosh")], None);
        assert_eq!(r.resolve("hello {{name}}").unwrap(), "hello kawoosh");
    }

    #[test]
    fn test_multiple_variables() {
        let r = make_resolver(
            &[("base_url", "http://localhost"), ("version", "v1")],
            None,
        );
        assert_eq!(
            r.resolve("{{base_url}}/api/{{version}}/users").unwrap(),
            "http://localhost/api/v1/users"
        );
    }

    #[test]
    fn test_environment_overrides_workspace() {
        let r = make_resolver(
            &[("base_url", "http://prod.example.com")],
            Some(&[("base_url", "http://localhost:3000")]),
        );
        assert_eq!(
            r.resolve("{{base_url}}/api").unwrap(),
            "http://localhost:3000/api"
        );
    }

    #[test]
    fn test_workspace_var_kept_when_not_overridden() {
        let r = make_resolver(
            &[("base_url", "http://prod.example.com"), ("version", "v1")],
            Some(&[("base_url", "http://localhost:3000")]),
        );
        assert_eq!(
            r.resolve("{{base_url}}/{{version}}").unwrap(),
            "http://localhost:3000/v1"
        );
    }

    #[test]
    fn test_variable_not_found() {
        let r = make_resolver(&[], None);
        let result = r.resolve("{{missing}}");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("missing"));
    }

    #[test]
    fn test_unclosed_variable() {
        let r = make_resolver(&[("x", "1")], None);
        let result = r.resolve("{{x");
        assert!(result.is_err());
    }

    #[test]
    fn test_whitespace_in_braces_trimmed() {
        let r = make_resolver(&[("name", "kawoosh")], None);
        assert_eq!(r.resolve("{{ name }}").unwrap(), "kawoosh");
    }

    #[test]
    fn test_no_substitution_on_single_brace() {
        let r = make_resolver(&[("x", "1")], None);
        assert_eq!(r.resolve("{x}").unwrap(), "{x}");
    }

    #[test]
    fn test_empty_string() {
        let r = make_resolver(&[], None);
        assert_eq!(r.resolve("").unwrap(), "");
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `VariableResolver` not defined

- [ ] **Step 3: Implement VariableResolver**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/variables.rs`:

```rust
use std::collections::HashMap;

use crate::errors::KawooshError;

pub struct VariableResolver {
    variables: HashMap<String, String>,
}

impl VariableResolver {
    pub fn new(
        workspace_vars: &HashMap<String, String>,
        env_vars: Option<&HashMap<String, String>>,
    ) -> Self {
        let mut variables = workspace_vars.clone();
        if let Some(env) = env_vars {
            for (k, v) in env {
                variables.insert(k.clone(), v.clone());
            }
        }
        Self { variables }
    }

    pub fn resolve(&self, template: &str) -> Result<String, KawooshError> {
        let mut result = String::with_capacity(template.len());
        let mut chars = template.chars().peekable();

        while let Some(c) = chars.next() {
            if c == '{' && chars.peek() == Some(&'{') {
                chars.next(); // consume second '{'
                let mut var_name = String::new();
                loop {
                    match chars.next() {
                        Some('}') if chars.peek() == Some(&'}') => {
                            chars.next(); // consume second '}'
                            break;
                        }
                        Some(ch) => var_name.push(ch),
                        None => {
                            return Err(KawooshError::InvalidRequest(
                                "Unclosed variable reference".to_string(),
                            ));
                        }
                    }
                }
                let var_name = var_name.trim();
                match self.variables.get(var_name) {
                    Some(value) => result.push_str(value),
                    None => {
                        return Err(KawooshError::VariableNotFound(
                            var_name.to_string(),
                        ));
                    }
                }
            } else {
                result.push(c);
            }
        }

        Ok(result)
    }
}
```

- [ ] **Step 4: Register module in lib.rs**

Update `crates/kawoosh-core/src/lib.rs`:

```rust
pub mod auth;
pub mod collection;
pub mod environment;
pub mod errors;
pub mod request;
pub mod variables;
pub mod workspace;
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 34 tests pass (previous 24 + 10 variable tests)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/variables.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add VariableResolver with two-level variable resolution"
```

---

### Task 9: Workspace loader

**Files:**
- Create: `crates/kawoosh-core/src/loader.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/loader.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn write_fixture(dir: &std::path::Path) {
        // kawoosh.yaml
        fs::write(
            dir.join("kawoosh.yaml"),
            r#"
name: Test API
schema_version: 1
variables:
  base_url: "http://localhost:3000"
"#,
        )
        .unwrap();

        // environments/
        let env_dir = dir.join("environments");
        fs::create_dir_all(&env_dir).unwrap();
        fs::write(
            env_dir.join("dev.yaml"),
            r#"
name: Development
variables:
  base_url: "http://localhost:4000"
"#,
        )
        .unwrap();
        fs::write(
            env_dir.join("prod.yaml"),
            r#"
name: Production
variables:
  base_url: "https://api.example.com"
"#,
        )
        .unwrap();

        // collections/users/
        let users_dir = dir.join("collections").join("users");
        fs::create_dir_all(&users_dir).unwrap();
        fs::write(
            users_dir.join("collection.yaml"),
            "name: Users\n",
        )
        .unwrap();
        fs::write(
            users_dir.join("get-users.yaml"),
            r#"
name: Get Users
method: GET
url: "{{base_url}}/users"
"#,
        )
        .unwrap();
        fs::write(
            users_dir.join("create-user.yaml"),
            r#"
name: Create User
method: POST
url: "{{base_url}}/users"
"#,
        )
        .unwrap();
    }

    #[test]
    fn test_load_workspace_config() {
        let tmp = TempDir::new().unwrap();
        write_fixture(tmp.path());
        let ws = Workspace::load(tmp.path()).unwrap();
        assert_eq!(ws.config.name, "Test API");
        assert_eq!(ws.config.schema_version, 1);
    }

    #[test]
    fn test_load_environments() {
        let tmp = TempDir::new().unwrap();
        write_fixture(tmp.path());
        let ws = Workspace::load(tmp.path()).unwrap();
        assert_eq!(ws.environments.len(), 2);
        assert!(ws.environments.contains_key("dev"));
        assert!(ws.environments.contains_key("prod"));
        assert_eq!(ws.environments["dev"].name, "Development");
    }

    #[test]
    fn test_load_collections() {
        let tmp = TempDir::new().unwrap();
        write_fixture(tmp.path());
        let ws = Workspace::load(tmp.path()).unwrap();
        assert_eq!(ws.collections.len(), 1);
        assert_eq!(ws.collections[0].config.name, "Users");
    }

    #[test]
    fn test_load_requests_sorted_alphabetically() {
        let tmp = TempDir::new().unwrap();
        write_fixture(tmp.path());
        let ws = Workspace::load(tmp.path()).unwrap();
        let requests = &ws.collections[0].requests;
        assert_eq!(requests.len(), 2);
        // create-user.yaml sorts before get-users.yaml
        assert_eq!(requests[0].0, "create-user.yaml");
        assert_eq!(requests[1].0, "get-users.yaml");
    }

    #[test]
    fn test_load_no_kawoosh_yaml_errors() {
        let tmp = TempDir::new().unwrap();
        let result = Workspace::load(tmp.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Workspace not found"));
    }

    #[test]
    fn test_load_no_environments_dir_ok() {
        let tmp = TempDir::new().unwrap();
        std::fs::write(
            tmp.path().join("kawoosh.yaml"),
            "name: Minimal\nschema_version: 1\n",
        )
        .unwrap();
        let ws = Workspace::load(tmp.path()).unwrap();
        assert!(ws.environments.is_empty());
        assert!(ws.collections.is_empty());
    }

    #[test]
    fn test_load_collection_without_config_uses_dir_name() {
        let tmp = TempDir::new().unwrap();
        std::fs::write(
            tmp.path().join("kawoosh.yaml"),
            "name: Test\nschema_version: 1\n",
        )
        .unwrap();
        let col_dir = tmp.path().join("collections").join("misc");
        std::fs::create_dir_all(&col_dir).unwrap();
        std::fs::write(
            col_dir.join("ping.yaml"),
            "name: Ping\nmethod: GET\nurl: http://localhost/ping\n",
        )
        .unwrap();
        let ws = Workspace::load(tmp.path()).unwrap();
        assert_eq!(ws.collections[0].config.name, "misc");
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `Workspace` not defined

- [ ] **Step 3: Implement Workspace loader**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/loader.rs`:

```rust
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::collection::CollectionConfig;
use crate::environment::Environment;
use crate::errors::KawooshError;
use crate::request::Request;
use crate::workspace::WorkspaceConfig;

#[derive(Debug)]
pub struct Workspace {
    pub config: WorkspaceConfig,
    pub environments: HashMap<String, Environment>,
    pub collections: Vec<Collection>,
    pub root: PathBuf,
}

#[derive(Debug)]
pub struct Collection {
    pub config: CollectionConfig,
    pub requests: Vec<(String, Request)>,
    pub path: PathBuf,
}

impl Workspace {
    pub fn load(path: &Path) -> Result<Self, KawooshError> {
        let workspace_file = path.join("kawoosh.yaml");
        if !workspace_file.exists() {
            return Err(KawooshError::WorkspaceNotFound(
                path.display().to_string(),
            ));
        }

        let config: WorkspaceConfig =
            serde_yaml::from_str(&std::fs::read_to_string(&workspace_file)?)?;

        let environments = Self::load_environments(path)?;
        let collections = Self::load_collections(path)?;

        Ok(Workspace {
            config,
            environments,
            collections,
            root: path.to_path_buf(),
        })
    }

    fn load_environments(
        root: &Path,
    ) -> Result<HashMap<String, Environment>, KawooshError> {
        let mut environments = HashMap::new();
        let env_dir = root.join("environments");
        if !env_dir.exists() {
            return Ok(environments);
        }

        for entry in std::fs::read_dir(&env_dir)? {
            let entry = entry?;
            let file_path = entry.path();
            let is_yaml = file_path
                .extension()
                .map_or(false, |e| e == "yaml" || e == "yml");
            if !is_yaml {
                continue;
            }
            let env: Environment =
                serde_yaml::from_str(&std::fs::read_to_string(&file_path)?)?;
            let stem = file_path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .to_string();
            environments.insert(stem, env);
        }

        Ok(environments)
    }

    fn load_collections(
        root: &Path,
    ) -> Result<Vec<Collection>, KawooshError> {
        let mut collections = Vec::new();
        let col_dir = root.join("collections");
        if !col_dir.exists() {
            return Ok(collections);
        }

        let mut entries: Vec<_> = std::fs::read_dir(&col_dir)?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .collect();
        entries.sort_by_key(|e| e.file_name());

        for entry in entries {
            let col = Self::load_collection(&entry.path())?;
            collections.push(col);
        }

        Ok(collections)
    }

    fn load_collection(path: &Path) -> Result<Collection, KawooshError> {
        let config_file = path.join("collection.yaml");
        let config: CollectionConfig = if config_file.exists() {
            serde_yaml::from_str(&std::fs::read_to_string(&config_file)?)?
        } else {
            CollectionConfig {
                name: path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_string(),
                auth: None,
            }
        };

        let mut request_entries: Vec<_> = std::fs::read_dir(path)?
            .filter_map(|e| e.ok())
            .filter(|e| {
                let p = e.path();
                let is_yaml = p
                    .extension()
                    .map_or(false, |ext| ext == "yaml" || ext == "yml");
                let name = e.file_name().to_string_lossy().to_string();
                is_yaml && name != "collection.yaml" && name != "collection.yml"
            })
            .collect();
        request_entries.sort_by_key(|e| e.file_name());

        let mut requests = Vec::new();
        for entry in request_entries {
            let file_path = entry.path();
            let file_name =
                file_path.file_name().unwrap().to_string_lossy().to_string();
            let content = std::fs::read_to_string(&file_path)?;
            let request = Request::from_yaml(&content)?;
            requests.push((file_name, request));
        }

        Ok(Collection {
            config,
            requests,
            path: path.to_path_buf(),
        })
    }
}
```

- [ ] **Step 4: Register module in lib.rs**

Update `crates/kawoosh-core/src/lib.rs`:

```rust
pub mod auth;
pub mod collection;
pub mod environment;
pub mod errors;
pub mod loader;
pub mod request;
pub mod variables;
pub mod workspace;
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 41 tests pass (previous 34 + 7 loader tests)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/loader.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add Workspace loader — scans directories into in-memory workspace"
```

---

### Task 10: Integration test with full workspace

**Files:**
- Create: `crates/kawoosh-core/tests/workspace_integration.rs`

This test validates the entire pipeline end-to-end: load a workspace from disk, resolve variables, verify request details.

- [ ] **Step 1: Write integration test**

Create `crates/kawoosh-core/tests/workspace_integration.rs`:

```rust
use std::fs;
use tempfile::TempDir;

use kawoosh_core::loader::Workspace;
use kawoosh_core::request::Request;
use kawoosh_core::variables::VariableResolver;

#[test]
fn test_full_workspace_load_and_variable_resolution() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    // Write workspace config
    fs::write(
        root.join("kawoosh.yaml"),
        r#"
name: Integration Test API
schema_version: 1
variables:
  base_url: "http://prod.example.com"
  api_version: "v1"
auth:
  type: bearer
  token_ref: "kawoosh:test:token"
"#,
    )
    .unwrap();

    // Write environments
    let env_dir = root.join("environments");
    fs::create_dir_all(&env_dir).unwrap();
    fs::write(
        env_dir.join("dev.yaml"),
        r#"
name: Development
variables:
  base_url: "http://localhost:3000"
"#,
    )
    .unwrap();

    // Write collection with requests
    let users_dir = root.join("collections").join("users");
    fs::create_dir_all(&users_dir).unwrap();
    fs::write(
        users_dir.join("collection.yaml"),
        r#"
name: Users
auth:
  type: api_key
  key_name: X-API-Key
  in: header
  key_ref: "kawoosh:test:apikey"
"#,
    )
    .unwrap();
    fs::write(
        users_dir.join("01-list-users.yaml"),
        r#"
name: List Users
method: GET
url: "{{base_url}}/api/{{api_version}}/users"
headers:
  Accept: application/json
"#,
    )
    .unwrap();
    fs::write(
        users_dir.join("02-create-user.yaml"),
        r#"
name: Create User
method: POST
url: "{{base_url}}/api/{{api_version}}/users"
headers:
  Content-Type: application/json
body:
  type: json
  content:
    name: "Jane Doe"
after_response:
  extract:
    user_id: "$.data.id"
  assert:
    status: 201
"#,
    )
    .unwrap();

    // Write a GraphQL request
    let gql_dir = root.join("collections").join("graphql");
    fs::create_dir_all(&gql_dir).unwrap();
    fs::write(
        gql_dir.join("get-user.yaml"),
        r#"
name: Get User
url: "{{base_url}}/graphql"
graphql:
  query: "{ user(id: 1) { name } }"
"#,
    )
    .unwrap();

    // Load workspace
    let ws = Workspace::load(root).unwrap();

    // Verify workspace config
    assert_eq!(ws.config.name, "Integration Test API");
    assert_eq!(ws.config.schema_version, 1);

    // Verify environments loaded
    assert_eq!(ws.environments.len(), 1);
    assert_eq!(ws.environments["dev"].name, "Development");

    // Verify collections loaded and sorted
    assert_eq!(ws.collections.len(), 2);
    // "graphql" sorts before "users"
    assert_eq!(ws.collections[0].config.name, "graphql");
    assert_eq!(ws.collections[1].config.name, "Users");

    // Verify requests in users collection are alphabetically ordered
    let user_requests = &ws.collections[1].requests;
    assert_eq!(user_requests.len(), 2);
    assert_eq!(user_requests[0].0, "01-list-users.yaml");
    assert_eq!(user_requests[1].0, "02-create-user.yaml");

    // Verify GraphQL request parsed correctly
    let gql_requests = &ws.collections[0].requests;
    assert_eq!(gql_requests.len(), 1);
    assert!(matches!(&gql_requests[0].1, Request::GraphQl(_)));

    // Resolve variables with dev environment
    let resolver = VariableResolver::new(
        &ws.config.variables,
        Some(&ws.environments["dev"].variables),
    );

    // Verify environment overrides workspace
    match &user_requests[0].1 {
        Request::Rest(r) => {
            let resolved_url = resolver.resolve(&r.url).unwrap();
            assert_eq!(resolved_url, "http://localhost:3000/api/v1/users");
        }
        _ => panic!("Expected REST request"),
    }

    // Verify workspace variable used when not overridden
    let resolver_no_env = VariableResolver::new(&ws.config.variables, None);
    match &user_requests[0].1 {
        Request::Rest(r) => {
            let resolved_url = resolver_no_env.resolve(&r.url).unwrap();
            assert_eq!(resolved_url, "http://prod.example.com/api/v1/users");
        }
        _ => panic!("Expected REST request"),
    }
}
```

- [ ] **Step 2: Run integration test**

Run: `cargo test -p kawoosh-core --test workspace_integration`
Expected: PASS — 1 test passes

- [ ] **Step 3: Run full test suite**

Run: `cargo test -p kawoosh-core`
Expected: 42 tests pass (41 unit + 1 integration)

- [ ] **Step 4: Commit**

```bash
git add crates/kawoosh-core/tests/workspace_integration.rs
git commit -m "test: add full workspace integration test"
```
