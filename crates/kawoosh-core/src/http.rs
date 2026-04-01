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

    pub fn raw_client(&self) -> &reqwest::Client {
        &self.client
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

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{RequestBody, RestRequest};
    use crate::response::ResponseBody;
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
