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
}
