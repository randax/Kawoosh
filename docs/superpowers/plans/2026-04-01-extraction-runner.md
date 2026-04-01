# Kawoosh Extraction & Runner Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add JSONPath-based response extraction, assertions, and a collection runner that executes requests in sequence with variable carry-forward and stop-on-failure behavior.

**Architecture:** An `extraction` module evaluates JSONPath against response bodies and headers, producing extracted variables and assertion results. A `runner` module orchestrates collection execution: for each request, resolve variables (including previously extracted ones), apply auth, send, extract, assert, and carry variables forward.

**Tech Stack:** serde_json_path 0.7 (RFC 9535 JSONPath)

---

## File Structure

```
crates/kawoosh-core/
  Cargo.toml                    # modified: add serde_json_path
  src/
    lib.rs                      # modified: add new modules
    extraction.rs               # new: JSONPath extraction + assertions
    runner.rs                   # new: collection runner
  tests/
    runner_integration.rs       # new: end-to-end collection runner test
```

---

### Task 1: Extraction module

**Files:**
- Modify: `crates/kawoosh-core/Cargo.toml`
- Create: `crates/kawoosh-core/src/extraction.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Add serde_json_path to dependencies**

Add to `[dependencies]` in `crates/kawoosh-core/Cargo.toml`:
```toml
serde_json_path = "0.7"
```

- [ ] **Step 2: Write failing tests**

Create `crates/kawoosh-core/src/extraction.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{AfterResponse, AssertConfig};
    use crate::response::{HttpResponse, ResponseBody};
    use std::collections::HashMap;
    use std::time::Duration;

    fn json_response(status: u16, body: &str) -> HttpResponse {
        HttpResponse {
            status,
            status_text: "OK".to_string(),
            headers: HashMap::from([
                ("x-request-id".to_string(), "abc-123".to_string()),
                ("content-type".to_string(), "application/json".to_string()),
            ]),
            body: ResponseBody::Text(body.to_string()),
            duration: Duration::from_millis(50),
        }
    }

    #[test]
    fn test_extract_jsonpath_from_body() {
        let response = json_response(
            200,
            r#"{"data": {"id": 42, "name": "Jane"}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::from([
                ("user_id".to_string(), "$.data.id".to_string()),
                ("user_name".to_string(), "$.data.name".to_string()),
            ]),
            assert: None,
        };
        let result = process_after_response(&after, &response).unwrap();
        assert_eq!(result.variables["user_id"], "42");
        assert_eq!(result.variables["user_name"], "Jane");
    }

    #[test]
    fn test_extract_header_value() {
        let response = json_response(200, "{}");
        let after = AfterResponse {
            extract: HashMap::from([(
                "req_id".to_string(),
                "$.headers.x-request-id".to_string(),
            )]),
            assert: None,
        };
        let result = process_after_response(&after, &response).unwrap();
        assert_eq!(result.variables["req_id"], "abc-123");
    }

    #[test]
    fn test_assert_status_pass() {
        let response = json_response(200, "{}");
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: Some(200),
                body: None,
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.assertions_passed);
        assert!(result.assertion_failures.is_empty());
    }

    #[test]
    fn test_assert_status_fail() {
        let response = json_response(404, "{}");
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: Some(200),
                body: None,
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(!result.assertions_passed);
        assert!(result.assertion_failures[0].contains("200"));
        assert!(result.assertion_failures[0].contains("404"));
    }

    #[test]
    fn test_assert_body_string_pass() {
        let response = json_response(
            200,
            r#"{"data": {"email": "jane@example.com"}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: None,
                body: Some("$.data.email == 'jane@example.com'".to_string()),
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.assertions_passed);
    }

    #[test]
    fn test_assert_body_boolean_pass() {
        let response = json_response(
            200,
            r#"{"data": {"active": true}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: None,
                body: Some("$.data.active == true".to_string()),
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.assertions_passed);
    }

    #[test]
    fn test_assert_body_number_pass() {
        let response = json_response(
            200,
            r#"{"data": {"count": 42}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: None,
                body: Some("$.data.count == 42".to_string()),
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.assertions_passed);
    }

    #[test]
    fn test_assert_body_fail() {
        let response = json_response(
            200,
            r#"{"data": {"active": false}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: None,
                body: Some("$.data.active == true".to_string()),
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(!result.assertions_passed);
    }

    #[test]
    fn test_extract_from_binary_errors() {
        let response = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Binary(vec![0xFF]),
            duration: Duration::from_millis(10),
        };
        let after = AfterResponse {
            extract: HashMap::from([(
                "val".to_string(),
                "$.data".to_string(),
            )]),
            assert: None,
        };
        let result = process_after_response(&after, &response);
        assert!(result.is_err());
    }

    #[test]
    fn test_no_extractions_no_assertions() {
        let response = json_response(200, "{}");
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: None,
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.variables.is_empty());
        assert!(result.assertions_passed);
    }
}
```

- [ ] **Step 3: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `process_after_response` not defined

- [ ] **Step 4: Implement extraction module**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/extraction.rs`:

```rust
use std::collections::HashMap;

use serde_json_path::JsonPath;

use crate::errors::KawooshError;
use crate::request::AfterResponse;
use crate::response::{HttpResponse, ResponseBody};

pub struct ExtractionResult {
    pub variables: HashMap<String, String>,
    pub assertions_passed: bool,
    pub assertion_failures: Vec<String>,
}

pub fn process_after_response(
    after: &AfterResponse,
    response: &HttpResponse,
) -> Result<ExtractionResult, KawooshError> {
    let mut variables = HashMap::new();

    for (var_name, path_expr) in &after.extract {
        let value = extract_value(path_expr, response)?;
        variables.insert(var_name.clone(), value);
    }

    let mut assertion_failures = Vec::new();
    if let Some(assert_config) = &after.assert {
        if let Some(expected_status) = assert_config.status {
            if response.status != expected_status {
                assertion_failures.push(format!(
                    "Expected status {}, got {}",
                    expected_status, response.status
                ));
            }
        }
        if let Some(body_expr) = &assert_config.body {
            match evaluate_body_assertion(body_expr, response) {
                Ok(true) => {}
                Ok(false) => {
                    assertion_failures
                        .push(format!("Body assertion failed: {}", body_expr));
                }
                Err(e) => {
                    assertion_failures.push(format!(
                        "Body assertion error: {}",
                        e
                    ));
                }
            }
        }
    }

    Ok(ExtractionResult {
        variables,
        assertions_passed: assertion_failures.is_empty(),
        assertion_failures,
    })
}

fn extract_value(
    path_expr: &str,
    response: &HttpResponse,
) -> Result<String, KawooshError> {
    if let Some(header_name) = path_expr.strip_prefix("$.headers.") {
        return response
            .headers
            .get(header_name)
            .or_else(|| response.headers.get(&header_name.to_lowercase()))
            .cloned()
            .ok_or_else(|| {
                KawooshError::InvalidRequest(format!(
                    "Header not found: {}",
                    header_name
                ))
            });
    }

    let body_text = response.body.as_text().ok_or_else(|| {
        KawooshError::InvalidRequest(
            "Cannot extract from binary response".to_string(),
        )
    })?;
    let json: serde_json::Value =
        serde_json::from_str(body_text).map_err(|e| {
            KawooshError::InvalidRequest(format!(
                "Response body is not valid JSON: {}",
                e
            ))
        })?;

    let path = JsonPath::parse(path_expr).map_err(|e| {
        KawooshError::InvalidRequest(format!(
            "Invalid JSONPath: {}",
            e
        ))
    })?;
    let node_list = path.query(&json);
    let value = node_list.first().ok_or_else(|| {
        KawooshError::InvalidRequest(format!(
            "JSONPath returned no results: {}",
            path_expr
        ))
    })?;

    Ok(json_value_to_string(value))
}

fn evaluate_body_assertion(
    expr: &str,
    response: &HttpResponse,
) -> Result<bool, KawooshError> {
    let parts: Vec<&str> = expr.splitn(2, " == ").collect();
    if parts.len() != 2 {
        return Err(KawooshError::InvalidRequest(format!(
            "Invalid assertion expression (expected 'path == value'): {}",
            expr
        )));
    }

    let jsonpath_str = parts[0].trim();
    let expected_str = parts[1].trim();

    let body_text = response.body.as_text().ok_or_else(|| {
        KawooshError::InvalidRequest(
            "Cannot assert on binary response".to_string(),
        )
    })?;
    let json: serde_json::Value =
        serde_json::from_str(body_text).map_err(|e| {
            KawooshError::InvalidRequest(format!(
                "Response is not valid JSON: {}",
                e
            ))
        })?;

    let path = JsonPath::parse(jsonpath_str).map_err(|e| {
        KawooshError::InvalidRequest(format!(
            "Invalid JSONPath: {}",
            e
        ))
    })?;
    let node_list = path.query(&json);
    let actual = node_list.first().ok_or_else(|| {
        KawooshError::InvalidRequest(format!(
            "JSONPath returned no results: {}",
            jsonpath_str
        ))
    })?;

    let expected = parse_literal(expected_str)?;
    Ok(actual == &expected)
}

fn parse_literal(s: &str) -> Result<serde_json::Value, KawooshError> {
    if s == "true" {
        Ok(serde_json::Value::Bool(true))
    } else if s == "false" {
        Ok(serde_json::Value::Bool(false))
    } else if s == "null" {
        Ok(serde_json::Value::Null)
    } else if let Ok(n) = s.parse::<i64>() {
        Ok(serde_json::Value::Number(n.into()))
    } else if (s.starts_with('\'') && s.ends_with('\''))
        || (s.starts_with('"') && s.ends_with('"'))
    {
        Ok(serde_json::Value::String(s[1..s.len() - 1].to_string()))
    } else {
        Err(KawooshError::InvalidRequest(format!(
            "Cannot parse literal value: {}",
            s
        )))
    }
}

fn json_value_to_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => "null".to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}
```

- [ ] **Step 5: Register module in lib.rs**

Add `pub mod extraction;` to `crates/kawoosh-core/src/lib.rs` in alphabetical order (between `errors` and `http`).

- [ ] **Step 6: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 92 tests pass (82 previous + 10 extraction)

- [ ] **Step 7: Commit**

```bash
git add crates/kawoosh-core/Cargo.toml crates/kawoosh-core/src/extraction.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add JSONPath extraction and assertion engine"
```

---

### Task 2: Collection runner

**Files:**
- Create: `crates/kawoosh-core/src/runner.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/runner.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::collection::CollectionConfig;
    use crate::keychain::InMemorySecretStore;
    use crate::loader::Collection;
    use crate::request::Request;
    use crate::workspace::WorkspaceConfig;
    use serde_json::json;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn workspace_config(base_url: &str) -> WorkspaceConfig {
        WorkspaceConfig {
            name: "Test".to_string(),
            schema_version: 1,
            variables: HashMap::from([(
                "base_url".to_string(),
                base_url.to_string(),
            )]),
            auth: None,
        }
    }

    fn make_collection(requests: Vec<(&str, &str)>) -> Collection {
        let parsed: Vec<(String, Request)> = requests
            .into_iter()
            .map(|(name, yaml)| {
                (name.to_string(), Request::from_yaml(yaml).unwrap())
            })
            .collect();
        Collection {
            config: CollectionConfig {
                name: "Test Collection".to_string(),
                auth: None,
            },
            requests: parsed,
            path: std::path::PathBuf::from("/tmp/test"),
        }
    }

    #[tokio::test]
    async fn test_run_simple_collection() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/users"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"users": ["alice"]})),
            )
            .mount(&server)
            .await;

        let ws = workspace_config(&server.uri());
        let store = InMemorySecretStore::new(HashMap::new());
        let collection = make_collection(vec![(
            "get-users.yaml",
            r#"
name: Get Users
method: GET
url: "{{base_url}}/users"
"#,
        )]);

        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &RunOptions::default(),
        )
        .await
        .unwrap();

        assert!(result.success);
        assert_eq!(result.results.len(), 1);
        assert_eq!(result.results[0].response.status, 200);
    }

    #[tokio::test]
    async fn test_run_with_variable_carry_forward() {
        let server = MockServer::start().await;

        // First request returns a token
        Mock::given(method("POST"))
            .and(path("/login"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"token": "extracted-jwt"})),
            )
            .mount(&server)
            .await;

        // Second request expects the extracted token
        Mock::given(method("GET"))
            .and(path("/profile"))
            .and(header("Authorization", "Bearer extracted-jwt"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"name": "Alice"})),
            )
            .mount(&server)
            .await;

        let ws = workspace_config(&server.uri());
        let store = InMemorySecretStore::new(HashMap::new());
        let collection = make_collection(vec![
            (
                "01-login.yaml",
                r#"
name: Login
method: POST
url: "{{base_url}}/login"
after_response:
  extract:
    auth_token: "$.token"
  assert:
    status: 200
"#,
            ),
            (
                "02-profile.yaml",
                r#"
name: Get Profile
method: GET
url: "{{base_url}}/profile"
headers:
  Authorization: "Bearer {{auth_token}}"
after_response:
  assert:
    status: 200
"#,
            ),
        ]);

        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &RunOptions::default(),
        )
        .await
        .unwrap();

        assert!(result.success);
        assert_eq!(result.results.len(), 2);
        assert_eq!(result.results[0].response.status, 200);
        assert_eq!(result.results[1].response.status, 200);
    }

    #[tokio::test]
    async fn test_run_stops_on_assertion_failure() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/fail"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/never-reached"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let ws = workspace_config(&server.uri());
        let store = InMemorySecretStore::new(HashMap::new());
        let collection = make_collection(vec![
            (
                "01-fail.yaml",
                r#"
name: Failing Request
method: GET
url: "{{base_url}}/fail"
after_response:
  assert:
    status: 200
"#,
            ),
            (
                "02-skip.yaml",
                r#"
name: Should Not Run
method: GET
url: "{{base_url}}/never-reached"
"#,
            ),
        ]);

        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &RunOptions::default(),
        )
        .await
        .unwrap();

        assert!(!result.success);
        assert_eq!(result.results.len(), 1); // second request not executed
    }

    #[tokio::test]
    async fn test_run_continue_on_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/fail"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/ok"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let ws = workspace_config(&server.uri());
        let store = InMemorySecretStore::new(HashMap::new());
        let collection = make_collection(vec![
            (
                "01-fail.yaml",
                r#"
name: Failing Request
method: GET
url: "{{base_url}}/fail"
after_response:
  assert:
    status: 200
"#,
            ),
            (
                "02-ok.yaml",
                r#"
name: OK Request
method: GET
url: "{{base_url}}/ok"
"#,
            ),
        ]);

        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &RunOptions {
                continue_on_error: true,
            },
        )
        .await
        .unwrap();

        assert!(!result.success);
        assert_eq!(result.results.len(), 2); // both executed
        assert_eq!(result.results[1].response.status, 200);
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `run_collection` not defined

- [ ] **Step 3: Implement collection runner**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/runner.rs`:

```rust
use std::collections::HashMap;

use crate::auth_resolve::{apply_auth_to_request, effective_auth, resolve_auth};
use crate::errors::KawooshError;
use crate::extraction::{process_after_response, ExtractionResult};
use crate::http::HttpClient;
use crate::keychain::SecretStore;
use crate::loader::Collection;
use crate::request::Request;
use crate::resolve::resolve_rest_request;
use crate::response::HttpResponse;
use crate::variables::VariableResolver;
use crate::workspace::WorkspaceConfig;

pub struct RunResult {
    pub request_name: String,
    pub response: HttpResponse,
    pub extraction: Option<ExtractionResult>,
}

pub struct CollectionRunResult {
    pub results: Vec<RunResult>,
    pub success: bool,
}

pub struct RunOptions {
    pub continue_on_error: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            continue_on_error: false,
        }
    }
}

pub async fn run_collection(
    collection: &Collection,
    workspace_config: &WorkspaceConfig,
    environment_vars: Option<&HashMap<String, String>>,
    secret_store: &dyn SecretStore,
    options: &RunOptions,
) -> Result<CollectionRunResult, KawooshError> {
    let client = HttpClient::new();
    let mut extracted_vars: HashMap<String, String> = HashMap::new();
    let mut results = Vec::new();
    let mut success = true;

    for (_filename, request) in &collection.requests {
        let Request::Rest(rest_req) = request else {
            continue;
        };

        // Build merged variables: workspace + env + extracted (extracted wins)
        let mut all_vars = workspace_config.variables.clone();
        if let Some(env) = environment_vars {
            for (k, v) in env {
                all_vars.insert(k.clone(), v.clone());
            }
        }
        for (k, v) in &extracted_vars {
            all_vars.insert(k.clone(), v.clone());
        }
        let resolver = VariableResolver::new(&all_vars, None);

        // Resolve variables in request
        let mut resolved = resolve_rest_request(rest_req, &resolver)?;

        // Apply auth cascade
        let auth = effective_auth(
            rest_req.auth.as_ref(),
            collection.config.auth.as_ref(),
            workspace_config.auth.as_ref(),
        );
        if let Some(auth_config) = auth {
            let resolved_auth = resolve_auth(auth_config, secret_store)?;
            apply_auth_to_request(&mut resolved, &resolved_auth);
        }

        // Send request
        let response = client.send_rest(&resolved).await?;

        // Process after_response
        let extraction = if let Some(after) = &rest_req.after_response {
            let result = process_after_response(after, &response)?;
            extracted_vars.extend(result.variables.clone());
            if !result.assertions_passed {
                success = false;
                if !options.continue_on_error {
                    results.push(RunResult {
                        request_name: rest_req.name.clone(),
                        response,
                        extraction: Some(result),
                    });
                    break;
                }
            }
            Some(result)
        } else {
            None
        };

        results.push(RunResult {
            request_name: rest_req.name.clone(),
            response,
            extraction,
        });
    }

    Ok(CollectionRunResult { results, success })
}
```

- [ ] **Step 4: Register module in lib.rs**

Add `pub mod runner;` to `crates/kawoosh-core/src/lib.rs` in alphabetical order (between `response` and `variables`).

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 96 tests pass (92 previous + 4 runner)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/runner.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add collection runner with variable carry-forward and stop-on-failure"
```

---

### Task 3: Runner integration test

**Files:**
- Create: `crates/kawoosh-core/tests/runner_integration.rs`

Full workspace-level test: load workspace from YAML files on disk, run a collection against a mock server with extraction and variable carry-forward.

- [ ] **Step 1: Write integration test**

Create `crates/kawoosh-core/tests/runner_integration.rs`:

```rust
use std::collections::HashMap;
use std::fs;
use tempfile::TempDir;

use kawoosh_core::auth::AuthConfig;
use kawoosh_core::keychain::InMemorySecretStore;
use kawoosh_core::loader::Workspace;
use kawoosh_core::runner::{run_collection, RunOptions};
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn test_full_workspace_collection_run() {
    let server = MockServer::start().await;

    // Login endpoint returns a token
    Mock::given(method("POST"))
        .and(path("/api/v1/login"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data": {"token": "jwt-abc-123"}})),
        )
        .mount(&server)
        .await;

    // Protected endpoint expects the token
    Mock::given(method("GET"))
        .and(path("/api/v1/users"))
        .and(header("Authorization", "Bearer jwt-abc-123"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data": {"users": ["alice", "bob"]}})),
        )
        .mount(&server)
        .await;

    // Create workspace on disk
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();

    fs::write(
        root.join("kawoosh.yaml"),
        format!(
            r#"
name: Integration Test
schema_version: 1
variables:
  base_url: "{}"
  api_version: "v1"
auth:
  type: bearer
  token_ref: "kawoosh:test:token"
"#,
            server.uri()
        ),
    )
    .unwrap();

    let col_dir = root.join("collections").join("auth-flow");
    fs::create_dir_all(&col_dir).unwrap();
    fs::write(col_dir.join("collection.yaml"), "name: Auth Flow\n").unwrap();
    fs::write(
        col_dir.join("01-login.yaml"),
        r#"
name: Login
method: POST
url: "{{base_url}}/api/{{api_version}}/login"
after_response:
  extract:
    auth_token: "$.data.token"
  assert:
    status: 200
"#,
    )
    .unwrap();
    fs::write(
        col_dir.join("02-get-users.yaml"),
        r#"
name: Get Users
method: GET
url: "{{base_url}}/api/{{api_version}}/users"
headers:
  Authorization: "Bearer {{auth_token}}"
after_response:
  assert:
    status: 200
    body: "$.data.users[0] == 'alice'"
"#,
    )
    .unwrap();

    // Load workspace
    let ws = Workspace::load(root).unwrap();
    let store = InMemorySecretStore::new(HashMap::new());

    // Run the auth-flow collection
    let collection = &ws.collections[0];
    let result = run_collection(
        collection,
        &ws.config,
        None,
        &store,
        &RunOptions::default(),
    )
    .await
    .unwrap();

    assert!(result.success);
    assert_eq!(result.results.len(), 2);
    assert_eq!(result.results[0].request_name, "Login");
    assert_eq!(result.results[0].response.status, 200);
    assert_eq!(result.results[1].request_name, "Get Users");
    assert_eq!(result.results[1].response.status, 200);

    // Verify extraction happened
    let extraction = result.results[0].extraction.as_ref().unwrap();
    assert_eq!(extraction.variables["auth_token"], "jwt-abc-123");
}
```

- [ ] **Step 2: Run tests**

Run: `cargo test -p kawoosh-core --test runner_integration`
Expected: 1 test passes

Run: `cargo test -p kawoosh-core`
Expected: all tests pass

- [ ] **Step 3: Commit**

```bash
git add crates/kawoosh-core/tests/runner_integration.rs
git commit -m "test: add collection runner integration test with extraction and carry-forward"
```
