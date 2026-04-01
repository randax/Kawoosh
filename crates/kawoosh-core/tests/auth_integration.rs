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
    let yaml = r#"
name: Get Users
method: GET
url: "{{base_url}}/users"
"#;
    let mut request = match Request::from_yaml(yaml).unwrap() {
        Request::Rest(r) => r,
        _ => panic!("Expected REST"),
    };

    let ws_auth = AuthConfig::Bearer {
        token_ref: "kawoosh:myapi:token".to_string(),
    };

    let store = InMemorySecretStore::new(HashMap::from([(
        "kawoosh:myapi:token".to_string(),
        "live-token-xyz".to_string(),
    )]));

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

    let mut vars = HashMap::new();
    vars.insert("base_url".to_string(), server.uri());
    let resolver = VariableResolver::new(&vars, None);
    request = resolve_rest_request(&request, &resolver).unwrap();

    let auth = effective_auth(None, None, Some(&ws_auth)).unwrap();
    let resolved_auth = resolve_auth(auth, &store).unwrap();
    apply_auth_to_request(&mut request, &resolved_auth);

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

    let auth =
        effective_auth(Some(&req_auth), None, Some(&ws_auth)).unwrap();
    let resolved_auth = resolve_auth(auth, &store).unwrap();
    apply_auth_to_request(&mut request, &resolved_auth);

    let client = HttpClient::new();
    let response = client.send_rest(&request).await.unwrap();
    assert_eq!(response.status, 200);
}
