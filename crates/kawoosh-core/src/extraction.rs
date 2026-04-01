use std::collections::HashMap;

use serde_json_path::JsonPath;

use crate::errors::KawooshError;
use crate::request::AfterResponse;
use crate::response::HttpResponse;

#[derive(Debug, Clone)]
pub struct ExtractionResult {
    pub variables: HashMap<String, String>,
    pub assertions_passed: bool,
    pub assertion_failures: Vec<String>,
}

pub fn process_after_response(
    after: &AfterResponse,
    response: &HttpResponse,
) -> Result<ExtractionResult, KawooshError> {
    let mut variables = HashMap::new();

    for (var_name, path_expr) in &after.extract {
        let value = extract_value(path_expr, response)?;
        variables.insert(var_name.clone(), value);
    }

    let mut assertion_failures = Vec::new();
    if let Some(assert_config) = &after.assert {
        if let Some(expected_status) = assert_config.status {
            if response.status != expected_status {
                assertion_failures.push(format!(
                    "Expected status {}, got {}",
                    expected_status, response.status
                ));
            }
        }
        if let Some(body_expr) = &assert_config.body {
            match evaluate_body_assertion(body_expr, response) {
                Ok(true) => {}
                Ok(false) => {
                    assertion_failures
                        .push(format!("Body assertion failed: {}", body_expr));
                }
                Err(e) => {
                    assertion_failures.push(format!(
                        "Body assertion error: {}",
                        e
                    ));
                }
            }
        }
    }

    Ok(ExtractionResult {
        variables,
        assertions_passed: assertion_failures.is_empty(),
        assertion_failures,
    })
}

fn extract_value(
    path_expr: &str,
    response: &HttpResponse,
) -> Result<String, KawooshError> {
    if let Some(header_name) = path_expr.strip_prefix("$.headers.") {
        return response
            .headers
            .get(header_name)
            .or_else(|| response.headers.get(&header_name.to_lowercase()))
            .cloned()
            .ok_or_else(|| {
                KawooshError::InvalidRequest(format!(
                    "Header not found: {}",
                    header_name
                ))
            });
    }

    let body_text = response.body.as_text().ok_or_else(|| {
        KawooshError::InvalidRequest(
            "Cannot extract from binary response".to_string(),
        )
    })?;
    let json: serde_json::Value =
        serde_json::from_str(body_text).map_err(|e| {
            KawooshError::InvalidRequest(format!(
                "Response body is not valid JSON: {}",
                e
            ))
        })?;

    let path = JsonPath::parse(path_expr).map_err(|e| {
        KawooshError::InvalidRequest(format!(
            "Invalid JSONPath: {}",
            e
        ))
    })?;
    let node_list = path.query(&json);
    let value = node_list.first().ok_or_else(|| {
        KawooshError::InvalidRequest(format!(
            "JSONPath returned no results: {}",
            path_expr
        ))
    })?;

    Ok(json_value_to_string(value))
}

fn evaluate_body_assertion(
    expr: &str,
    response: &HttpResponse,
) -> Result<bool, KawooshError> {
    let parts: Vec<&str> = expr.splitn(2, " == ").collect();
    if parts.len() != 2 {
        return Err(KawooshError::InvalidRequest(format!(
            "Invalid assertion expression (expected 'path == value'): {}",
            expr
        )));
    }

    let jsonpath_str = parts[0].trim();
    let expected_str = parts[1].trim();

    let body_text = response.body.as_text().ok_or_else(|| {
        KawooshError::InvalidRequest(
            "Cannot assert on binary response".to_string(),
        )
    })?;
    let json: serde_json::Value =
        serde_json::from_str(body_text).map_err(|e| {
            KawooshError::InvalidRequest(format!(
                "Response is not valid JSON: {}",
                e
            ))
        })?;

    let path = JsonPath::parse(jsonpath_str).map_err(|e| {
        KawooshError::InvalidRequest(format!(
            "Invalid JSONPath: {}",
            e
        ))
    })?;
    let node_list = path.query(&json);
    let actual = node_list.first().ok_or_else(|| {
        KawooshError::InvalidRequest(format!(
            "JSONPath returned no results: {}",
            jsonpath_str
        ))
    })?;

    let expected = parse_literal(expected_str)?;
    Ok(actual == &expected)
}

fn parse_literal(s: &str) -> Result<serde_json::Value, KawooshError> {
    if s == "true" {
        Ok(serde_json::Value::Bool(true))
    } else if s == "false" {
        Ok(serde_json::Value::Bool(false))
    } else if s == "null" {
        Ok(serde_json::Value::Null)
    } else if let Ok(n) = s.parse::<i64>() {
        Ok(serde_json::Value::Number(n.into()))
    } else if (s.starts_with('\'') && s.ends_with('\''))
        || (s.starts_with('"') && s.ends_with('"'))
    {
        Ok(serde_json::Value::String(s[1..s.len() - 1].to_string()))
    } else {
        Err(KawooshError::InvalidRequest(format!(
            "Cannot parse literal value: {}",
            s
        )))
    }
}

fn json_value_to_string(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        serde_json::Value::Null => "null".to_string(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::request::{AfterResponse, AssertConfig};
    use crate::response::{HttpResponse, ResponseBody};
    use std::collections::HashMap;
    use std::time::Duration;

    fn json_response(status: u16, body: &str) -> HttpResponse {
        HttpResponse {
            status,
            status_text: "OK".to_string(),
            headers: HashMap::from([
                ("x-request-id".to_string(), "abc-123".to_string()),
                ("content-type".to_string(), "application/json".to_string()),
            ]),
            body: ResponseBody::Text(body.to_string()),
            duration: Duration::from_millis(50),
        }
    }

    #[test]
    fn test_extract_jsonpath_from_body() {
        let response = json_response(
            200,
            r#"{"data": {"id": 42, "name": "Jane"}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::from([
                ("user_id".to_string(), "$.data.id".to_string()),
                ("user_name".to_string(), "$.data.name".to_string()),
            ]),
            assert: None,
        };
        let result = process_after_response(&after, &response).unwrap();
        assert_eq!(result.variables["user_id"], "42");
        assert_eq!(result.variables["user_name"], "Jane");
    }

    #[test]
    fn test_extract_header_value() {
        let response = json_response(200, "{}");
        let after = AfterResponse {
            extract: HashMap::from([(
                "req_id".to_string(),
                "$.headers.x-request-id".to_string(),
            )]),
            assert: None,
        };
        let result = process_after_response(&after, &response).unwrap();
        assert_eq!(result.variables["req_id"], "abc-123");
    }

    #[test]
    fn test_assert_status_pass() {
        let response = json_response(200, "{}");
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: Some(200),
                body: None,
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.assertions_passed);
        assert!(result.assertion_failures.is_empty());
    }

    #[test]
    fn test_assert_status_fail() {
        let response = json_response(404, "{}");
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: Some(200),
                body: None,
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(!result.assertions_passed);
        assert!(result.assertion_failures[0].contains("200"));
        assert!(result.assertion_failures[0].contains("404"));
    }

    #[test]
    fn test_assert_body_string_pass() {
        let response = json_response(
            200,
            r#"{"data": {"email": "jane@example.com"}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: None,
                body: Some("$.data.email == 'jane@example.com'".to_string()),
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.assertions_passed);
    }

    #[test]
    fn test_assert_body_boolean_pass() {
        let response = json_response(
            200,
            r#"{"data": {"active": true}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: None,
                body: Some("$.data.active == true".to_string()),
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.assertions_passed);
    }

    #[test]
    fn test_assert_body_number_pass() {
        let response = json_response(
            200,
            r#"{"data": {"count": 42}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: None,
                body: Some("$.data.count == 42".to_string()),
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.assertions_passed);
    }

    #[test]
    fn test_assert_body_fail() {
        let response = json_response(
            200,
            r#"{"data": {"active": false}}"#,
        );
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: Some(AssertConfig {
                status: None,
                body: Some("$.data.active == true".to_string()),
            }),
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(!result.assertions_passed);
    }

    #[test]
    fn test_extract_from_binary_errors() {
        let response = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Binary(vec![0xFF]),
            duration: Duration::from_millis(10),
        };
        let after = AfterResponse {
            extract: HashMap::from([(
                "val".to_string(),
                "$.data".to_string(),
            )]),
            assert: None,
        };
        let result = process_after_response(&after, &response);
        assert!(result.is_err());
    }

    #[test]
    fn test_no_extractions_no_assertions() {
        let response = json_response(200, "{}");
        let after = AfterResponse {
            extract: HashMap::new(),
            assert: None,
        };
        let result = process_after_response(&after, &response).unwrap();
        assert!(result.variables.is_empty());
        assert!(result.assertions_passed);
    }
}
