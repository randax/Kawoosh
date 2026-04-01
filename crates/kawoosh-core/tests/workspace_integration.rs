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
