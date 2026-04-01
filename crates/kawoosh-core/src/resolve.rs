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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{
        GraphQlRequest, RequestBody, RestRequest, WebSocketRequest,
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
