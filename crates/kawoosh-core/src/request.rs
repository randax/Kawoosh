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
