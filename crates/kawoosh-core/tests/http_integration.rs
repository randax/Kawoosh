use std::collections::HashMap;

use kawoosh_core::http::HttpClient;
use kawoosh_core::request::Request;
use kawoosh_core::resolve::resolve_rest_request;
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
