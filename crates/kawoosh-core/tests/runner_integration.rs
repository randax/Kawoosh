use std::collections::HashMap;
use std::fs;
use tempfile::TempDir;

use kawoosh_core::http::HttpClient;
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
    let client = HttpClient::new();
    let result = run_collection(
        collection,
        &ws.config,
        None,
        &store,
        &client,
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
