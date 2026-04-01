use std::collections::HashMap;
use std::time::Duration;

const DISPLAY_THRESHOLD_BYTES: usize = 5 * 1024 * 1024; // 5MB

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub headers: HashMap<String, String>,
    pub body: ResponseBody,
    pub duration: Duration,
}

#[derive(Debug, Clone)]
pub enum ResponseBody {
    Text(String),
    Binary(Vec<u8>),
}

impl HttpResponse {
    pub fn body_size(&self) -> usize {
        match &self.body {
            ResponseBody::Text(s) => s.len(),
            ResponseBody::Binary(b) => b.len(),
        }
    }

    pub fn exceeds_display_threshold(&self) -> bool {
        self.body_size() > DISPLAY_THRESHOLD_BYTES
    }
}

impl ResponseBody {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            ResponseBody::Text(s) => Some(s),
            ResponseBody::Binary(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn test_text_body_size() {
        let response = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Text("hello".to_string()),
            duration: Duration::from_millis(100),
        };
        assert_eq!(response.body_size(), 5);
    }

    #[test]
    fn test_binary_body_size() {
        let response = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Binary(vec![0u8; 1024]),
            duration: Duration::from_millis(50),
        };
        assert_eq!(response.body_size(), 1024);
    }

    #[test]
    fn test_body_as_text() {
        let body = ResponseBody::Text("{\"key\": \"value\"}".to_string());
        assert_eq!(body.as_text(), Some("{\"key\": \"value\"}"));
    }

    #[test]
    fn test_binary_body_as_text_returns_none() {
        let body = ResponseBody::Binary(vec![0xFF, 0xD8]);
        assert_eq!(body.as_text(), None);
    }

    #[test]
    fn test_is_over_size_threshold() {
        let small = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Text("small".to_string()),
            duration: Duration::from_millis(10),
        };
        assert!(!small.exceeds_display_threshold());

        let large = HttpResponse {
            status: 200,
            status_text: "OK".to_string(),
            headers: HashMap::new(),
            body: ResponseBody::Binary(vec![0u8; 6_000_000]),
            duration: Duration::from_millis(10),
        };
        assert!(large.exceeds_display_threshold());
    }
}
