use std::collections::HashMap;

use crate::errors::KawooshError;

pub struct VariableResolver {
    variables: HashMap<String, String>,
}

impl VariableResolver {
    pub fn new(
        workspace_vars: &HashMap<String, String>,
        env_vars: Option<&HashMap<String, String>>,
    ) -> Self {
        let mut variables = workspace_vars.clone();
        if let Some(env) = env_vars {
            for (k, v) in env {
                variables.insert(k.clone(), v.clone());
            }
        }
        Self { variables }
    }

    pub fn resolve(&self, template: &str) -> Result<String, KawooshError> {
        let mut result = String::with_capacity(template.len());
        let mut chars = template.chars().peekable();

        while let Some(c) = chars.next() {
            if c == '{' && chars.peek() == Some(&'{') {
                chars.next(); // consume second '{'
                let mut var_name = String::new();
                loop {
                    match chars.next() {
                        Some('}') if chars.peek() == Some(&'}') => {
                            chars.next(); // consume second '}'
                            break;
                        }
                        Some(ch) => var_name.push(ch),
                        None => {
                            return Err(KawooshError::InvalidRequest(
                                "Unclosed variable reference".to_string(),
                            ));
                        }
                    }
                }
                let var_name = var_name.trim();
                match self.variables.get(var_name) {
                    Some(value) => result.push_str(value),
                    None => {
                        return Err(KawooshError::VariableNotFound(
                            var_name.to_string(),
                        ));
                    }
                }
            } else {
                result.push(c);
            }
        }

        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn make_resolver(
        ws: &[(&str, &str)],
        env: Option<&[(&str, &str)]>,
    ) -> VariableResolver {
        let ws_vars: HashMap<String, String> =
            ws.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let env_vars: Option<HashMap<String, String>> =
            env.map(|e| e.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect());
        VariableResolver::new(&ws_vars, env_vars.as_ref())
    }

    #[test]
    fn test_no_variables() {
        let r = make_resolver(&[], None);
        assert_eq!(r.resolve("hello world").unwrap(), "hello world");
    }

    #[test]
    fn test_single_variable() {
        let r = make_resolver(&[("name", "kawoosh")], None);
        assert_eq!(r.resolve("hello {{name}}").unwrap(), "hello kawoosh");
    }

    #[test]
    fn test_multiple_variables() {
        let r = make_resolver(
            &[("base_url", "http://localhost"), ("version", "v1")],
            None,
        );
        assert_eq!(
            r.resolve("{{base_url}}/api/{{version}}/users").unwrap(),
            "http://localhost/api/v1/users"
        );
    }

    #[test]
    fn test_environment_overrides_workspace() {
        let r = make_resolver(
            &[("base_url", "http://prod.example.com")],
            Some(&[("base_url", "http://localhost:3000")]),
        );
        assert_eq!(
            r.resolve("{{base_url}}/api").unwrap(),
            "http://localhost:3000/api"
        );
    }

    #[test]
    fn test_workspace_var_kept_when_not_overridden() {
        let r = make_resolver(
            &[("base_url", "http://prod.example.com"), ("version", "v1")],
            Some(&[("base_url", "http://localhost:3000")]),
        );
        assert_eq!(
            r.resolve("{{base_url}}/{{version}}").unwrap(),
            "http://localhost:3000/v1"
        );
    }

    #[test]
    fn test_variable_not_found() {
        let r = make_resolver(&[], None);
        let result = r.resolve("{{missing}}");
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("missing"));
    }

    #[test]
    fn test_unclosed_variable() {
        let r = make_resolver(&[("x", "1")], None);
        let result = r.resolve("{{x");
        assert!(result.is_err());
    }

    #[test]
    fn test_whitespace_in_braces_trimmed() {
        let r = make_resolver(&[("name", "kawoosh")], None);
        assert_eq!(r.resolve("{{ name }}").unwrap(), "kawoosh");
    }

    #[test]
    fn test_no_substitution_on_single_brace() {
        let r = make_resolver(&[("x", "1")], None);
        assert_eq!(r.resolve("{x}").unwrap(), "{x}");
    }

    #[test]
    fn test_empty_string() {
        let r = make_resolver(&[], None);
        assert_eq!(r.resolve("").unwrap(), "");
    }
}
