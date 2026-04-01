use std::collections::HashMap;

use crate::auth_resolve::{apply_auth_to_request, effective_auth, resolve_auth};
use crate::errors::KawooshError;
use crate::extraction::{process_after_response, ExtractionResult};
use crate::graphql::execute_graphql;
use crate::http::HttpClient;
use crate::keychain::SecretStore;
use crate::loader::Collection;
use crate::request::Request;
use crate::resolve::{resolve_graphql_request, resolve_rest_request};
use crate::response::HttpResponse;
use crate::variables::VariableResolver;
use crate::workspace::WorkspaceConfig;

#[derive(Debug)]
pub struct RunResult {
    pub request_name: String,
    pub response: HttpResponse,
    pub extraction: Option<ExtractionResult>,
}

#[derive(Debug)]
pub struct CollectionRunResult {
    pub results: Vec<RunResult>,
    pub success: bool,
}

#[derive(Default)]
pub struct RunOptions {
    pub continue_on_error: bool,
}

pub async fn run_collection(
    collection: &Collection,
    workspace_config: &WorkspaceConfig,
    environment_vars: Option<&HashMap<String, String>>,
    secret_store: &dyn SecretStore,
    client: &HttpClient,
    options: &RunOptions,
) -> Result<CollectionRunResult, KawooshError> {
    let mut extracted_vars: HashMap<String, String> = HashMap::new();
    let mut results = Vec::new();
    let mut success = true;

    for (_filename, request) in &collection.requests {
        match request {
            Request::Rest(rest_req) => {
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

                let mut resolved =
                    resolve_rest_request(rest_req, &resolver)?;

                let auth = effective_auth(
                    rest_req.auth.as_ref(),
                    collection.config.auth.as_ref(),
                    workspace_config.auth.as_ref(),
                );
                if let Some(auth_config) = auth {
                    let resolved_auth =
                        resolve_auth(auth_config, secret_store)?;
                    apply_auth_to_request(&mut resolved, &resolved_auth);
                }

                let response = client.send_rest(&resolved).await?;

                let extraction =
                    if let Some(after) = &rest_req.after_response {
                        let result =
                            process_after_response(after, &response)?;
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
            Request::GraphQl(gql_req) => {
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

                let resolved =
                    resolve_graphql_request(gql_req, &resolver)?;

                let response =
                    execute_graphql(client, &resolved).await?;

                let extraction =
                    if let Some(after) = &gql_req.after_response {
                        let result =
                            process_after_response(after, &response)?;
                        extracted_vars.extend(result.variables.clone());
                        if !result.assertions_passed {
                            success = false;
                            if !options.continue_on_error {
                                results.push(RunResult {
                                    request_name: gql_req.name.clone(),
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
                    request_name: gql_req.name.clone(),
                    response,
                    extraction,
                });
            }
            Request::WebSocket(_) => {
                continue;
            }
        }
    }

    Ok(CollectionRunResult { results, success })
}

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

        let client = HttpClient::new();
        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &client,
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

        Mock::given(method("POST"))
            .and(path("/login"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"token": "extracted-jwt"})),
            )
            .mount(&server)
            .await;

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

        let client = HttpClient::new();
        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &client,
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

        let client = HttpClient::new();
        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &client,
            &RunOptions::default(),
        )
        .await
        .unwrap();

        assert!(!result.success);
        assert_eq!(result.results.len(), 1);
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

        let client = HttpClient::new();
        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &client,
            &RunOptions {
                continue_on_error: true,
            },
        )
        .await
        .unwrap();

        assert!(!result.success);
        assert_eq!(result.results.len(), 2);
        assert_eq!(result.results[1].response.status, 200);
    }

    #[tokio::test]
    async fn test_run_collection_with_graphql() {
        let server = MockServer::start().await;

        Mock::given(method("POST"))
            .and(path("/graphql"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({
                    "data": {"user": {"id": "1", "name": "Alice"}}
                })),
            )
            .mount(&server)
            .await;

        let ws = workspace_config(&server.uri());
        let store = InMemorySecretStore::new(HashMap::new());

        // Build a GraphQL request directly since YAML with {{ }} is tricky
        let gql_request = Request::GraphQl(crate::request::GraphQlRequest {
            name: "Get User".to_string(),
            url: format!("{}/graphql", server.uri()),
            headers: HashMap::new(),
            query: "{ user(id: 1) { id name } }".to_string(),
            variables: HashMap::new(),
            auth: None,
            after_response: None,
        });

        let collection = Collection {
            config: CollectionConfig {
                name: "GQL Collection".to_string(),
                auth: None,
            },
            requests: vec![("get-user.yaml".to_string(), gql_request)],
            path: std::path::PathBuf::from("/tmp/test"),
        };

        let client = HttpClient::new();
        let result = run_collection(
            &collection,
            &ws,
            None,
            &store,
            &client,
            &RunOptions::default(),
        )
        .await
        .unwrap();

        assert!(result.success);
        assert_eq!(result.results.len(), 1);
        assert_eq!(result.results[0].request_name, "Get User");
        assert_eq!(result.results[0].response.status, 200);
        assert!(result.results[0]
            .response
            .body
            .as_text()
            .unwrap()
            .contains("Alice"));
    }
}
