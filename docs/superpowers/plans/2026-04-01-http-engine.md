# Kawoosh HTTP & REST Engine Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add async HTTP request execution to kawoosh-core — send REST requests via reqwest, return structured responses with timing, and resolve `{{variables}}` in request fields before sending.

**Architecture:** An `HttpClient` wrapping reqwest that takes a `RestRequest` (from Plan 1) and returns an `HttpResponse`. A `resolve_request` function applies the `VariableResolver` to all string fields in a request before execution. Tests use wiremock for mock HTTP servers.

**Tech Stack:** reqwest 0.12 (json + multipart features), serde_json 1, tokio 1 (dev), wiremock 0.6 (dev)

---

## File Structure

```
crates/kawoosh-core/
  Cargo.toml                    # modified: add reqwest, serde_json, wiremock
  src/
    lib.rs                      # modified: add new modules
    errors.rs                   # modified: add HttpError variant
    response.rs                 # new: HttpResponse, ResponseBody
    http.rs                     # new: HttpClient, body serialization
    resolve.rs                  # new: resolve_request(), resolve_yaml_value()
  tests/
    http_integration.rs         # new: end-to-end HTTP test
```

---

### Task 1: Add dependencies and HttpError variant

**Files:**
- Modify: `crates/kawoosh-core/Cargo.toml`
- Modify: `crates/kawoosh-core/src/errors.rs`

- [ ] **Step 1: Update `crates/kawoosh-core/Cargo.toml`**

```toml
[package]
name = "kawoosh-core"
version = "0.1.0"
edition = "2021"

[dependencies]
reqwest = { version = "0.12", features = ["json", "multipart"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
serde_yaml = "0.9"
thiserror = "2"

[dev-dependencies]
tempfile = "3"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
wiremock = "0.6"
```

- [ ] **Step 2: Write failing test for HttpError**

Add to the `tests` module in `crates/kawoosh-core/src/errors.rs`:

```rust
    #[test]
    fn test_http_error_display() {
        let err = KawooshError::HttpError("connection refused".to_string());
        assert_eq!(err.to_string(), "HTTP error: connection refused");
    }
```

- [ ] **Step 3: Run test to verify it fails**

Run: `cargo test -p kawoosh-core test_http_error_display`
Expected: FAIL — no variant `HttpError`

- [ ] **Step 4: Add HttpError variant to KawooshError**

Add after the `InvalidRequest` variant in `crates/kawoosh-core/src/errors.rs`:

```rust
    #[error("HTTP error: {0}")]
    HttpError(String),
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 43 tests pass (42 previous + 1 new)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/Cargo.toml crates/kawoosh-core/src/errors.rs
git commit -m "feat: add reqwest/serde_json deps and HttpError variant"
```

---

### Task 2: Response model

**Files:**
- Create: `crates/kawoosh-core/src/response.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/response.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_text_body_size() {
        let response = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Text("hello".to_string()),
            duration: Duration::from_millis(100),
        };
        assert_eq!(response.body_size(), 5);
    }

    #[test]
    fn test_binary_body_size() {
        let response = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Binary(vec![0u8; 1024]),
            duration: Duration::from_millis(50),
        };
        assert_eq!(response.body_size(), 1024);
    }

    #[test]
    fn test_body_as_text() {
        let body = ResponseBody::Text("{\"key\": \"value\"}".to_string());
        assert_eq!(body.as_text(), Some("{\"key\": \"value\"}"));
    }

    #[test]
    fn test_binary_body_as_text_returns_none() {
        let body = ResponseBody::Binary(vec![0xFF, 0xD8]);
        assert_eq!(body.as_text(), None);
    }

    #[test]
    fn test_is_over_size_threshold() {
        let small = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Text("small".to_string()),
            duration: Duration::from_millis(10),
        };
        assert!(!small.exceeds_display_threshold());

        let large = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Binary(vec![0u8; 6_000_000]),
            duration: Duration::from_millis(10),
        };
        assert!(large.exceeds_display_threshold());
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `HttpResponse` not defined

- [ ] **Step 3: Implement response model**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/response.rs`:

```rust
use std::collections::HashMap;
use std::time::Duration;

const DISPLAY_THRESHOLD_BYTES: usize = 5 * 1024 * 1024; // 5MB

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: HashMap<String, String>,
    pub body: ResponseBody,
    pub duration: Duration,
}

#[derive(Debug, Clone)]
pub enum ResponseBody {
    Text(String),
    Binary(Vec<u8>),
}

impl HttpResponse {
    pub fn body_size(&self) -> usize {
        match &self.body {
            ResponseBody::Text(s) => s.len(),
            ResponseBody::Binary(b) => b.len(),
        }
    }

    pub fn exceeds_display_threshold(&self) -> bool {
        self.body_size() > DISPLAY_THRESHOLD_BYTES
    }
}

impl ResponseBody {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            ResponseBody::Text(s) => Some(s),
            ResponseBody::Binary(_) => None,
        }
    }
}
```

- [ ] **Step 4: Register module in lib.rs**

Add `pub mod response;` to `crates/kawoosh-core/src/lib.rs` in alphabetical order.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 48 tests pass (43 previous + 5 response)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/response.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add HttpResponse model with body size threshold"
```

---

### Task 3: HTTP client

**Files:**
- Create: `crates/kawoosh-core/src/http.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

This is the core HTTP execution engine. It takes a `RestRequest` and sends it via reqwest, returning an `HttpResponse`. Handles all HTTP verbs, headers, and body types (JSON, form-urlencoded, raw text, binary file, multipart).

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/http.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{AfterResponse, AssertConfig, RequestBody, RestRequest};
    use serde_json::json;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn rest_request(m: &str, url: &str) -> RestRequest {
        RestRequest {
            name: "test".to_string(),
            method: m.to_string(),
            url: url.to_string(),
            headers: HashMap::new(),
            body: None,
            auth: None,
            after_response: None,
        }
    }

    #[tokio::test]
    async fn test_get_request() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/users"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"users": []}))
                    .append_header("X-Custom", "test-value"),
            )
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = rest_request("GET", &format!("{}/users", server.uri()));
        let resp = client.send_rest(&req).await.unwrap();

        assert_eq!(resp.status, 200);
        assert_eq!(resp.status_text, "OK");
        assert_eq!(resp.headers["x-custom"], "test-value");
        assert!(resp.body.as_text().unwrap().contains("users"));
        assert!(resp.duration.as_secs() < 5);
    }

    #[tokio::test]
    async fn test_post_json_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/users"))
            .and(body_json(json!({"name": "Jane"})))
            .respond_with(ResponseTemplate::new(201))
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let mut req = rest_request("POST", &format!("{}/users", server.uri()));
        req.body = Some(RequestBody {
            body_type: "json".to_string(),
            content: serde_yaml::to_value(json!({"name": "Jane"})).unwrap(),
        });
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 201);
    }

    #[tokio::test]
    async fn test_put_request() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/users/1"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = rest_request("PUT", &format!("{}/users/1", server.uri()));
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 200);
    }

    #[tokio::test]
    async fn test_patch_request() {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/users/1"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = rest_request("PATCH", &format!("{}/users/1", server.uri()));
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 200);
    }

    #[tokio::test]
    async fn test_delete_request() {
        let server = MockServer::start().await;
        Mock::given(method("DELETE"))
            .and(path("/users/1"))
            .respond_with(ResponseTemplate::new(204))
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = rest_request("DELETE", &format!("{}/users/1", server.uri()));
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 204);
    }

    #[tokio::test]
    async fn test_head_request() {
        let server = MockServer::start().await;
        Mock::given(method("HEAD"))
            .and(path("/health"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = rest_request("HEAD", &format!("{}/health", server.uri()));
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 200);
    }

    #[tokio::test]
    async fn test_options_request() {
        let server = MockServer::start().await;
        Mock::given(method("OPTIONS"))
            .and(path("/api"))
            .respond_with(
                ResponseTemplate::new(200)
                    .append_header("Allow", "GET, POST, OPTIONS"),
            )
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = rest_request("OPTIONS", &format!("{}/api", server.uri()));
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 200);
        assert!(resp.headers["allow"].contains("GET"));
    }

    #[tokio::test]
    async fn test_custom_headers_sent() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(header("Authorization", "Bearer mytoken"))
            .and(header("Accept", "application/json"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let mut req = rest_request("GET", &format!("{}/", server.uri()));
        req.headers
            .insert("Authorization".to_string(), "Bearer mytoken".to_string());
        req.headers
            .insert("Accept".to_string(), "application/json".to_string());
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 200);
    }

    #[tokio::test]
    async fn test_form_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/login"))
            .and(header("content-type", "application/x-www-form-urlencoded"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let mut req = rest_request("POST", &format!("{}/login", server.uri()));
        req.body = Some(RequestBody {
            body_type: "form".to_string(),
            content: serde_yaml::to_value(json!({"user": "admin", "pass": "secret"})).unwrap(),
        });
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 200);
    }

    #[tokio::test]
    async fn test_text_body() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/raw"))
            .respond_with(ResponseTemplate::new(200))
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let mut req = rest_request("POST", &format!("{}/raw", server.uri()));
        req.body = Some(RequestBody {
            body_type: "text".to_string(),
            content: serde_yaml::Value::String("raw text payload".to_string()),
        });
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 200);
    }

    #[tokio::test]
    async fn test_binary_response() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/image"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_bytes(vec![0xFF, 0xD8, 0xFF, 0xE0])
                    .append_header("Content-Type", "image/jpeg"),
            )
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = rest_request("GET", &format!("{}/image", server.uri()));
        let resp = client.send_rest(&req).await.unwrap();
        assert_eq!(resp.status, 200);
        match &resp.body {
            ResponseBody::Binary(bytes) => assert_eq!(bytes, &[0xFF, 0xD8, 0xFF, 0xE0]),
            _ => panic!("Expected binary body for image/jpeg"),
        }
    }

    #[tokio::test]
    async fn test_connection_error() {
        let client = HttpClient::new();
        let req = rest_request("GET", "http://127.0.0.1:1");
        let result = client.send_rest(&req).await;
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("HTTP error"));
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `HttpClient` not defined

- [ ] **Step 3: Implement HttpClient**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/http.rs`:

```rust
use std::collections::HashMap;
use std::time::Instant;

use crate::errors::KawooshError;
use crate::request::{RequestBody, RestRequest};
use crate::response::{HttpResponse, ResponseBody};

pub struct HttpClient {
    client: reqwest::Client,
}

impl HttpClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    pub async fn send_rest(
        &self,
        request: &RestRequest,
    ) -> Result<HttpResponse, KawooshError> {
        let start = Instant::now();

        let method = reqwest::Method::from_bytes(request.method.as_bytes())
            .map_err(|e| {
                KawooshError::InvalidRequest(format!(
                    "Invalid HTTP method: {}",
                    e
                ))
            })?;

        let mut builder = self.client.request(method, &request.url);

        for (key, value) in &request.headers {
            builder = builder.header(key, value);
        }

        if let Some(body) = &request.body {
            builder = self.apply_body(builder, body)?;
        }

        let response = builder
            .send()
            .await
            .map_err(|e| KawooshError::HttpError(e.to_string()))?;

        let duration = start.elapsed();
        let status = response.status().as_u16();
        let status_text = response
            .status()
            .canonical_reason()
            .unwrap_or("")
            .to_string();

        let headers: HashMap<String, String> = response
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.to_string(),
                    v.to_str().unwrap_or("").to_string(),
                )
            })
            .collect();

        let content_type = headers
            .get("content-type")
            .cloned()
            .unwrap_or_default();

        let bytes = response
            .bytes()
            .await
            .map_err(|e| KawooshError::HttpError(e.to_string()))?;

        let body = if is_text_content_type(&content_type) {
            ResponseBody::Text(
                String::from_utf8_lossy(&bytes).to_string(),
            )
        } else {
            ResponseBody::Binary(bytes.to_vec())
        };

        Ok(HttpResponse {
            status,
            status_text,
            headers,
            body,
            duration,
        })
    }

    fn apply_body(
        &self,
        builder: reqwest::RequestBuilder,
        body: &RequestBody,
    ) -> Result<reqwest::RequestBuilder, KawooshError> {
        match body.body_type.as_str() {
            "json" => {
                let json_value =
                    serde_json::to_value(&body.content).map_err(|e| {
                        KawooshError::InvalidRequest(format!(
                            "Failed to serialize JSON body: {}",
                            e
                        ))
                    })?;
                Ok(builder.json(&json_value))
            }
            "form" => {
                let json_value =
                    serde_json::to_value(&body.content).map_err(|e| {
                        KawooshError::InvalidRequest(format!(
                            "Failed to serialize form body: {}",
                            e
                        ))
                    })?;
                Ok(builder.form(&json_value))
            }
            "text" => {
                let text = match &body.content {
                    serde_yaml::Value::String(s) => s.clone(),
                    other => serde_yaml::to_string(other)
                        .unwrap_or_default()
                        .trim()
                        .to_string(),
                };
                Ok(builder.body(text))
            }
            "binary" => {
                let path = match &body.content {
                    serde_yaml::Value::String(s) => s.clone(),
                    _ => {
                        return Err(KawooshError::InvalidRequest(
                            "Binary body content must be a file path"
                                .to_string(),
                        ))
                    }
                };
                let bytes = std::fs::read(&path)?;
                Ok(builder.body(bytes))
            }
            other => Err(KawooshError::InvalidRequest(format!(
                "Unknown body type: {}",
                other
            ))),
        }
    }
}

fn is_text_content_type(content_type: &str) -> bool {
    content_type.starts_with("text/")
        || content_type.contains("json")
        || content_type.contains("xml")
        || content_type.contains("html")
        || content_type.contains("javascript")
        || content_type.contains("yaml")
}
```

- [ ] **Step 4: Register module in lib.rs**

Add `pub mod http;` to `crates/kawoosh-core/src/lib.rs` in alphabetical order.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 60 tests pass (48 previous + 12 HTTP tests)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/http.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add HttpClient with reqwest — all verbs, JSON/form/text/binary bodies"
```

---

### Task 4: Request variable resolution

**Files:**
- Create: `crates/kawoosh-core/src/resolve.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

This module resolves `{{variable}}` references in all string fields of a request before sending. It recursively resolves YAML values (strings, maps, sequences).

- [ ] **Step 1: Write failing tests**

Create `crates/kawoosh-core/src/resolve.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{
        AfterResponse, AssertConfig, GraphQlRequest, RequestBody,
        RestRequest, WebSocketRequest,
    };
    use std::collections::HashMap;

    fn resolver() -> VariableResolver {
        let mut ws = HashMap::new();
        ws.insert("base_url".to_string(), "http://api.example.com".to_string());
        ws.insert("version".to_string(), "v1".to_string());
        ws.insert("token".to_string(), "abc123".to_string());
        VariableResolver::new(&ws, None)
    }

    #[test]
    fn test_resolve_rest_url_and_headers() {
        let r = resolver();
        let req = RestRequest {
            name: "test".to_string(),
            method: "GET".to_string(),
            url: "{{base_url}}/api/{{version}}/users".to_string(),
            headers: HashMap::from([
                ("Authorization".to_string(), "Bearer {{token}}".to_string()),
                ("Accept".to_string(), "application/json".to_string()),
            ]),
            body: None,
            auth: None,
            after_response: None,
        };
        let resolved = resolve_rest_request(&req, &r).unwrap();
        assert_eq!(resolved.url, "http://api.example.com/api/v1/users");
        assert_eq!(resolved.headers["Authorization"], "Bearer abc123");
        assert_eq!(resolved.headers["Accept"], "application/json");
    }

    #[test]
    fn test_resolve_rest_json_body() {
        let r = resolver();
        let req = RestRequest {
            name: "test".to_string(),
            method: "POST".to_string(),
            url: "{{base_url}}/users".to_string(),
            headers: HashMap::new(),
            body: Some(RequestBody {
                body_type: "json".to_string(),
                content: serde_yaml::to_value(
                    serde_json::json!({"url": "{{base_url}}/callback"}),
                )
                .unwrap(),
            }),
            auth: None,
            after_response: None,
        };
        let resolved = resolve_rest_request(&req, &r).unwrap();
        let body = resolved.body.unwrap();
        let content_str = serde_yaml::to_string(&body.content).unwrap();
        assert!(content_str.contains("http://api.example.com/callback"));
    }

    #[test]
    fn test_resolve_preserves_non_string_body_values() {
        let r = resolver();
        let req = RestRequest {
            name: "test".to_string(),
            method: "POST".to_string(),
            url: "{{base_url}}".to_string(),
            headers: HashMap::new(),
            body: Some(RequestBody {
                body_type: "json".to_string(),
                content: serde_yaml::to_value(serde_json::json!({"count": 42, "active": true}))
                    .unwrap(),
            }),
            auth: None,
            after_response: None,
        };
        let resolved = resolve_rest_request(&req, &r).unwrap();
        let body = resolved.body.unwrap();
        // Numbers and booleans should pass through unchanged
        let json: serde_json::Value = serde_json::to_value(&body.content).unwrap();
        assert_eq!(json["count"], 42);
        assert_eq!(json["active"], true);
    }

    #[test]
    fn test_resolve_missing_variable_errors() {
        let r = resolver();
        let req = RestRequest {
            name: "test".to_string(),
            method: "GET".to_string(),
            url: "{{unknown_host}}/api".to_string(),
            headers: HashMap::new(),
            body: None,
            auth: None,
            after_response: None,
        };
        let result = resolve_rest_request(&req, &r);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("unknown_host"));
    }

    #[test]
    fn test_resolve_graphql_request() {
        let r = resolver();
        let req = GraphQlRequest {
            name: "test".to_string(),
            url: "{{base_url}}/graphql".to_string(),
            headers: HashMap::from([(
                "Authorization".to_string(),
                "Bearer {{token}}".to_string(),
            )]),
            query: "{ users { id } }".to_string(),
            variables: HashMap::from([(
                "id".to_string(),
                serde_yaml::Value::String("{{version}}".to_string()),
            )]),
            auth: None,
            after_response: None,
        };
        let resolved = resolve_graphql_request(&req, &r).unwrap();
        assert_eq!(resolved.url, "http://api.example.com/graphql");
        assert_eq!(resolved.headers["Authorization"], "Bearer abc123");
        match resolved.variables.get("id").unwrap() {
            serde_yaml::Value::String(s) => assert_eq!(s, "v1"),
            _ => panic!("Expected string"),
        }
    }

    #[test]
    fn test_resolve_websocket_request() {
        let r = resolver();
        let req = WebSocketRequest {
            name: "test".to_string(),
            url: "ws://{{base_url}}/feed".to_string(),
            headers: HashMap::from([(
                "Authorization".to_string(),
                "Bearer {{token}}".to_string(),
            )]),
            auth: None,
        };
        let resolved = resolve_websocket_request(&req, &r).unwrap();
        assert_eq!(resolved.url, "ws://http://api.example.com/feed");
        assert_eq!(resolved.headers["Authorization"], "Bearer abc123");
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p kawoosh-core`
Expected: FAIL — `resolve_rest_request` not found

- [ ] **Step 3: Implement request resolution**

Add above the `#[cfg(test)]` block in `crates/kawoosh-core/src/resolve.rs`:

```rust
use std::collections::HashMap;

use crate::errors::KawooshError;
use crate::request::{
    GraphQlRequest, RequestBody, RestRequest, WebSocketRequest,
};
use crate::variables::VariableResolver;

pub fn resolve_rest_request(
    req: &RestRequest,
    resolver: &VariableResolver,
) -> Result<RestRequest, KawooshError> {
    Ok(RestRequest {
        name: req.name.clone(),
        method: req.method.clone(),
        url: resolver.resolve(&req.url)?,
        headers: resolve_headers(&req.headers, resolver)?,
        body: resolve_body(&req.body, resolver)?,
        auth: req.auth.clone(),
        after_response: req.after_response.clone(),
    })
}

pub fn resolve_graphql_request(
    req: &GraphQlRequest,
    resolver: &VariableResolver,
) -> Result<GraphQlRequest, KawooshError> {
    let mut resolved_vars = HashMap::new();
    for (k, v) in &req.variables {
        resolved_vars.insert(k.clone(), resolve_yaml_value(v, resolver)?);
    }
    Ok(GraphQlRequest {
        name: req.name.clone(),
        url: resolver.resolve(&req.url)?,
        headers: resolve_headers(&req.headers, resolver)?,
        query: req.query.clone(),
        variables: resolved_vars,
        auth: req.auth.clone(),
        after_response: req.after_response.clone(),
    })
}

pub fn resolve_websocket_request(
    req: &WebSocketRequest,
    resolver: &VariableResolver,
) -> Result<WebSocketRequest, KawooshError> {
    Ok(WebSocketRequest {
        name: req.name.clone(),
        url: resolver.resolve(&req.url)?,
        headers: resolve_headers(&req.headers, resolver)?,
        auth: req.auth.clone(),
    })
}

fn resolve_headers(
    headers: &HashMap<String, String>,
    resolver: &VariableResolver,
) -> Result<HashMap<String, String>, KawooshError> {
    let mut resolved = HashMap::new();
    for (k, v) in headers {
        resolved.insert(k.clone(), resolver.resolve(v)?);
    }
    Ok(resolved)
}

fn resolve_body(
    body: &Option<RequestBody>,
    resolver: &VariableResolver,
) -> Result<Option<RequestBody>, KawooshError> {
    match body {
        Some(b) => Ok(Some(RequestBody {
            body_type: b.body_type.clone(),
            content: resolve_yaml_value(&b.content, resolver)?,
        })),
        None => Ok(None),
    }
}

fn resolve_yaml_value(
    value: &serde_yaml::Value,
    resolver: &VariableResolver,
) -> Result<serde_yaml::Value, KawooshError> {
    match value {
        serde_yaml::Value::String(s) => {
            Ok(serde_yaml::Value::String(resolver.resolve(s)?))
        }
        serde_yaml::Value::Mapping(map) => {
            let mut new_map = serde_yaml::Mapping::new();
            for (k, v) in map {
                new_map.insert(
                    k.clone(),
                    resolve_yaml_value(v, resolver)?,
                );
            }
            Ok(serde_yaml::Value::Mapping(new_map))
        }
        serde_yaml::Value::Sequence(seq) => {
            let new_seq: Result<Vec<_>, _> = seq
                .iter()
                .map(|v| resolve_yaml_value(v, resolver))
                .collect();
            Ok(serde_yaml::Value::Sequence(new_seq?))
        }
        other => Ok(other.clone()),
    }
}
```

- [ ] **Step 4: Register module in lib.rs**

Add `pub mod resolve;` to `crates/kawoosh-core/src/lib.rs` in alphabetical order.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p kawoosh-core`
Expected: 66 tests pass (60 previous + 6 resolve)

- [ ] **Step 6: Commit**

```bash
git add crates/kawoosh-core/src/resolve.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add request variable resolution for REST/GraphQL/WebSocket"
```

---

### Task 5: Integration test

**Files:**
- Create: `crates/kawoosh-core/tests/http_integration.rs`

End-to-end test: parse a REST request from YAML, resolve variables, send it to a mock server, verify the response.

- [ ] **Step 1: Write integration test**

Create `crates/kawoosh-core/tests/http_integration.rs`:

```rust
use std::collections::HashMap;

use kawoosh_core::http::HttpClient;
use kawoosh_core::request::Request;
use kawoosh_core::resolve::resolve_rest_request;
use kawoosh_core::response::ResponseBody;
use kawoosh_core::variables::VariableResolver;
use serde_json::json;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn test_yaml_to_http_roundtrip() {
    // 1. Parse request from YAML
    let yaml = r#"
name: Create User
method: POST
url: "{{base_url}}/api/{{version}}/users"
headers:
  Content-Type: application/json
  Authorization: "Bearer {{token}}"
body:
  type: json
  content:
    name: "Jane Doe"
    email: "jane@example.com"
"#;
    let request = match Request::from_yaml(yaml).unwrap() {
        Request::Rest(r) => r,
        _ => panic!("Expected REST request"),
    };

    // 2. Set up mock server
    let server = MockServer::start().await;
    let mut vars = HashMap::new();
    vars.insert("base_url".to_string(), server.uri());
    vars.insert("version".to_string(), "v1".to_string());
    vars.insert("token".to_string(), "test-token-123".to_string());

    Mock::given(method("POST"))
        .and(path("/api/v1/users"))
        .and(header("Authorization", "Bearer test-token-123"))
        .and(body_json(json!({"name": "Jane Doe", "email": "jane@example.com"})))
        .respond_with(
            ResponseTemplate::new(201)
                .set_body_json(json!({"id": 42, "name": "Jane Doe"})),
        )
        .mount(&server)
        .await;

    // 3. Resolve variables
    let resolver = VariableResolver::new(&vars, None);
    let resolved = resolve_rest_request(&request, &resolver).unwrap();
    assert!(resolved.url.contains("/api/v1/users"));
    assert_eq!(
        resolved.headers["Authorization"],
        "Bearer test-token-123"
    );

    // 4. Send request
    let client = HttpClient::new();
    let response = client.send_rest(&resolved).await.unwrap();

    // 5. Verify response
    assert_eq!(response.status, 201);
    let body_text = response.body.as_text().unwrap();
    assert!(body_text.contains("Jane Doe"));
    assert!(body_text.contains("42"));
    assert!(response.duration.as_secs() < 5);
}

#[tokio::test]
async fn test_get_with_environment_override() {
    let yaml = r#"
name: List Users
method: GET
url: "{{base_url}}/users"
headers:
  Accept: application/json
"#;
    let request = match Request::from_yaml(yaml).unwrap() {
        Request::Rest(r) => r,
        _ => panic!("Expected REST request"),
    };

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"users": ["alice", "bob"]})),
        )
        .mount(&server)
        .await;

    // Workspace variable points to production
    let mut ws_vars = HashMap::new();
    ws_vars.insert(
        "base_url".to_string(),
        "http://prod.example.com".to_string(),
    );

    // Environment overrides to mock server
    let mut env_vars = HashMap::new();
    env_vars.insert("base_url".to_string(), server.uri());

    let resolver = VariableResolver::new(&ws_vars, Some(&env_vars));
    let resolved = resolve_rest_request(&request, &resolver).unwrap();
    assert!(resolved.url.starts_with(&server.uri()));

    let client = HttpClient::new();
    let response = client.send_rest(&resolved).await.unwrap();
    assert_eq!(response.status, 200);
    assert!(response.body.as_text().unwrap().contains("alice"));
}
```

- [ ] **Step 2: Run integration test**

Run: `cargo test -p kawoosh-core --test http_integration`
Expected: 2 tests pass

- [ ] **Step 3: Run full test suite**

Run: `cargo test -p kawoosh-core`
Expected: 68 tests pass (66 unit + 2 integration)

- [ ] **Step 4: Commit**

```bash
git add crates/kawoosh-core/tests/http_integration.rs
git commit -m "test: add HTTP integration tests — YAML parse → resolve → send → verify"
```
