use std::collections::HashMap;
use std::time::Instant;

use crate::errors::KawooshError;
use crate::http::HttpClient;
use crate::request::GraphQlRequest;
use crate::response::{HttpResponse, ResponseBody};

pub async fn execute_graphql(
    client: &HttpClient,
    request: &GraphQlRequest,
) -> Result<HttpResponse, KawooshError> {
    let start = Instant::now();

    // Convert serde_yaml::Value variables to serde_json::Value
    let variables: serde_json::Value = {
        let mut map = serde_json::Map::new();
        for (k, v) in &request.variables {
            let json_val = serde_json::to_value(v).map_err(|e| {
                KawooshError::InvalidRequest(format!(
                    "Failed to convert GraphQL variable '{}': {}",
                    k, e
                ))
            })?;
            map.insert(k.clone(), json_val);
        }
        serde_json::Value::Object(map)
    };

    let body = serde_json::json!({
        "query": request.query,
        "variables": variables,
    });

    let mut builder = client
        .raw_client()
        .post(&request.url)
        .header("Content-Type", "application/json")
        .json(&body);

    for (key, value) in &request.headers {
        builder = builder.header(key, value);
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
            (k.to_string(), v.to_str().unwrap_or("").to_string())
        })
        .collect();

    let bytes = response
        .bytes()
        .await
        .map_err(|e| KawooshError::HttpError(e.to_string()))?;

    let body_response =
        ResponseBody::Text(String::from_utf8_lossy(&bytes).to_string());

    Ok(HttpResponse {
        status,
        status_text,
        headers,
        body: body_response,
        duration,
    })
}

// --- Schema introspection ---

const INTROSPECTION_QUERY: &str = r#"
query IntrospectionQuery {
  __schema {
    queryType { name }
    mutationType { name }
    types {
      kind
      name
      fields(includeDeprecated: false) {
        name
        args {
          name
          type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
        }
        type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }
      }
    }
  }
}
"#;

#[derive(Debug, Clone)]
pub struct GraphQlSchema {
    pub query_type: Option<String>,
    pub mutation_type: Option<String>,
    pub types: HashMap<String, SchemaType>,
}

#[derive(Debug, Clone)]
pub struct SchemaType {
    pub name: String,
    pub kind: String,
    pub fields: Vec<SchemaField>,
}

#[derive(Debug, Clone)]
pub struct SchemaField {
    pub name: String,
    pub type_ref: String,
    pub args: Vec<SchemaArg>,
}

#[derive(Debug, Clone)]
pub struct SchemaArg {
    pub name: String,
    pub type_ref: String,
}

#[derive(Debug, serde::Deserialize)]
struct IntrospectionResult {
    data: IntrospectionData,
}

#[derive(Debug, serde::Deserialize)]
struct IntrospectionData {
    __schema: IntrospectionSchema,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct IntrospectionSchema {
    query_type: Option<IntrospectionNameRef>,
    mutation_type: Option<IntrospectionNameRef>,
    types: Vec<IntrospectionType>,
}

#[derive(Debug, serde::Deserialize)]
struct IntrospectionNameRef {
    name: String,
}

#[derive(Debug, serde::Deserialize)]
struct IntrospectionType {
    kind: String,
    name: Option<String>,
    fields: Option<Vec<IntrospectionField>>,
}

#[derive(Debug, serde::Deserialize)]
struct IntrospectionField {
    name: String,
    args: Vec<IntrospectionArg>,
    #[serde(rename = "type")]
    field_type: IntrospectionTypeRef,
}

#[derive(Debug, serde::Deserialize)]
struct IntrospectionArg {
    name: String,
    #[serde(rename = "type")]
    arg_type: IntrospectionTypeRef,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct IntrospectionTypeRef {
    kind: String,
    name: Option<String>,
    of_type: Option<Box<IntrospectionTypeRef>>,
}

pub async fn introspect(
    client: &HttpClient,
    url: &str,
    headers: &HashMap<String, String>,
) -> Result<GraphQlSchema, KawooshError> {
    let request = GraphQlRequest {
        name: "__introspection".to_string(),
        url: url.to_string(),
        headers: headers.clone(),
        query: INTROSPECTION_QUERY.to_string(),
        variables: HashMap::new(),
        auth: None,
        after_response: None,
    };

    let response = execute_graphql(client, &request).await?;
    let body = response.body.as_text().ok_or_else(|| {
        KawooshError::InvalidRequest(
            "Introspection returned non-text response".to_string(),
        )
    })?;

    let result: IntrospectionResult =
        serde_json::from_str(body).map_err(|e| {
            KawooshError::InvalidRequest(format!(
                "Failed to parse introspection result: {}",
                e
            ))
        })?;

    let schema = &result.data.__schema;

    let mut types = HashMap::new();
    for t in &schema.types {
        let name = match &t.name {
            Some(n) => n.clone(),
            None => continue,
        };
        if name.starts_with("__") {
            continue;
        }

        let fields = t
            .fields
            .as_ref()
            .map(|fs| {
                fs.iter()
                    .map(|f| SchemaField {
                        name: f.name.clone(),
                        type_ref: format_type_ref(&f.field_type),
                        args: f
                            .args
                            .iter()
                            .map(|a| SchemaArg {
                                name: a.name.clone(),
                                type_ref: format_type_ref(&a.arg_type),
                            })
                            .collect(),
                    })
                    .collect()
            })
            .unwrap_or_default();

        types.insert(
            name.clone(),
            SchemaType {
                name,
                kind: t.kind.clone(),
                fields,
            },
        );
    }

    Ok(GraphQlSchema {
        query_type: schema.query_type.as_ref().map(|t| t.name.clone()),
        mutation_type: schema
            .mutation_type
            .as_ref()
            .map(|t| t.name.clone()),
        types,
    })
}

fn format_type_ref(t: &IntrospectionTypeRef) -> String {
    match t.kind.as_str() {
        "NON_NULL" => {
            if let Some(inner) = &t.of_type {
                format!("{}!", format_type_ref(inner))
            } else {
                "!".to_string()
            }
        }
        "LIST" => {
            if let Some(inner) = &t.of_type {
                format!("[{}]", format_type_ref(inner))
            } else {
                "[]".to_string()
            }
        }
        _ => t.name.clone().unwrap_or_else(|| "Unknown".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::GraphQlRequest;
    use serde_json::json;
    use std::collections::HashMap;
    use wiremock::matchers::{body_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn gql_request(url: &str, query: &str) -> GraphQlRequest {
        GraphQlRequest {
            name: "test".to_string(),
            url: url.to_string(),
            headers: HashMap::new(),
            query: query.to_string(),
            variables: HashMap::new(),
            auth: None,
            after_response: None,
        }
    }

    #[tokio::test]
    async fn test_execute_simple_query() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/graphql"))
            .and(header("content-type", "application/json"))
            .and(body_json(json!({
                "query": "{ users { id name } }",
                "variables": {}
            })))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({
                    "data": {"users": [{"id": "1", "name": "Alice"}]}
                })),
            )
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = gql_request(
            &format!("{}/graphql", server.uri()),
            "{ users { id name } }",
        );
        let resp = execute_graphql(&client, &req).await.unwrap();
        assert_eq!(resp.status, 200);
        let body = resp.body.as_text().unwrap();
        assert!(body.contains("Alice"));
    }

    #[tokio::test]
    async fn test_execute_with_variables() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/graphql"))
            .and(body_json(json!({
                "query": "query GetUser($id: ID!) { user(id: $id) { name } }",
                "variables": {"id": "42"}
            })))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({
                    "data": {"user": {"name": "Bob"}}
                })),
            )
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let mut req = gql_request(
            &format!("{}/graphql", server.uri()),
            "query GetUser($id: ID!) { user(id: $id) { name } }",
        );
        req.variables.insert(
            "id".to_string(),
            serde_yaml::Value::String("42".to_string()),
        );
        let resp = execute_graphql(&client, &req).await.unwrap();
        assert_eq!(resp.status, 200);
        assert!(resp.body.as_text().unwrap().contains("Bob"));
    }

    #[tokio::test]
    async fn test_execute_with_custom_headers() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/graphql"))
            .and(header("Authorization", "Bearer token"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"data": {}})),
            )
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let mut req = gql_request(
            &format!("{}/graphql", server.uri()),
            "{ me { id } }",
        );
        req.headers.insert(
            "Authorization".to_string(),
            "Bearer token".to_string(),
        );
        let resp = execute_graphql(&client, &req).await.unwrap();
        assert_eq!(resp.status, 200);
    }

    #[tokio::test]
    async fn test_execute_graphql_error_response() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/graphql"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({
                    "errors": [{"message": "Field 'foo' not found"}]
                })),
            )
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let req = gql_request(
            &format!("{}/graphql", server.uri()),
            "{ foo }",
        );
        let resp = execute_graphql(&client, &req).await.unwrap();
        assert_eq!(resp.status, 200);
        assert!(resp.body.as_text().unwrap().contains("errors"));
    }

    #[tokio::test]
    async fn test_introspect_schema() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/graphql"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({
                    "data": {
                        "__schema": {
                            "queryType": {"name": "Query"},
                            "mutationType": {"name": "Mutation"},
                            "types": [
                                {
                                    "kind": "OBJECT",
                                    "name": "Query",
                                    "fields": [
                                        {
                                            "name": "users",
                                            "args": [],
                                            "type": {
                                                "kind": "LIST",
                                                "name": null,
                                                "ofType": {
                                                    "kind": "OBJECT",
                                                    "name": "User",
                                                    "ofType": null
                                                }
                                            }
                                        },
                                        {
                                            "name": "user",
                                            "args": [
                                                {
                                                    "name": "id",
                                                    "type": {
                                                        "kind": "NON_NULL",
                                                        "name": null,
                                                        "ofType": {
                                                            "kind": "SCALAR",
                                                            "name": "ID",
                                                            "ofType": null
                                                        }
                                                    }
                                                }
                                            ],
                                            "type": {
                                                "kind": "OBJECT",
                                                "name": "User",
                                                "ofType": null
                                            }
                                        }
                                    ]
                                },
                                {
                                    "kind": "OBJECT",
                                    "name": "User",
                                    "fields": [
                                        {
                                            "name": "id",
                                            "args": [],
                                            "type": {"kind": "SCALAR", "name": "ID", "ofType": null}
                                        },
                                        {
                                            "name": "name",
                                            "args": [],
                                            "type": {"kind": "SCALAR", "name": "String", "ofType": null}
                                        },
                                        {
                                            "name": "email",
                                            "args": [],
                                            "type": {"kind": "SCALAR", "name": "String", "ofType": null}
                                        }
                                    ]
                                },
                                {
                                    "kind": "SCALAR",
                                    "name": "ID",
                                    "fields": null
                                },
                                {
                                    "kind": "SCALAR",
                                    "name": "String",
                                    "fields": null
                                }
                            ]
                        }
                    }
                })),
            )
            .mount(&server)
            .await;

        let client = HttpClient::new();
        let schema = introspect(
            &client,
            &format!("{}/graphql", server.uri()),
            &HashMap::new(),
        )
        .await
        .unwrap();

        assert_eq!(schema.query_type, Some("Query".to_string()));
        assert_eq!(schema.mutation_type, Some("Mutation".to_string()));

        let query_type = schema.types.get("Query").unwrap();
        assert_eq!(query_type.fields.len(), 2);
        assert!(query_type.fields.iter().any(|f| f.name == "users"));
        assert!(query_type.fields.iter().any(|f| f.name == "user"));

        let user_type = schema.types.get("User").unwrap();
        assert_eq!(user_type.fields.len(), 3);

        let user_field = query_type
            .fields
            .iter()
            .find(|f| f.name == "user")
            .unwrap();
        assert_eq!(user_field.args.len(), 1);
        assert_eq!(user_field.args[0].name, "id");
    }

    #[test]
    fn test_format_type_ref() {
        let json = json!({
            "kind": "NON_NULL",
            "name": null,
            "ofType": {
                "kind": "LIST",
                "name": null,
                "ofType": {
                    "kind": "OBJECT",
                    "name": "User",
                    "ofType": null
                }
            }
        });
        let type_ref: IntrospectionTypeRef =
            serde_json::from_value(json).unwrap();
        let display = format_type_ref(&type_ref);
        assert_eq!(display, "[User]!");
    }
}
