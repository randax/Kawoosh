use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Environment {
    pub name: String,
    #[serde(default)]
    pub variables: HashMap<String, String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_environment() {
        let yaml = r#"
name: Development
variables:
  base_url: "http://localhost:3000"
  debug: "true"
"#;
        let env: Environment = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(env.name, "Development");
        assert_eq!(env.variables.len(), 2);
        assert_eq!(env.variables["base_url"], "http://localhost:3000");
        assert_eq!(env.variables["debug"], "true");
    }

    #[test]
    fn test_parse_environment_no_variables() {
        let yaml = "name: Empty\n";
        let env: Environment = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(env.name, "Empty");
        assert!(env.variables.is_empty());
    }
}
