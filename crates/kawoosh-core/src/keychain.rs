use std::collections::HashMap;
use std::sync::RwLock;

use crate::errors::KawooshError;

pub trait SecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, KawooshError>;
    fn set(&self, key: &str, value: &str) -> Result<(), KawooshError>;
    fn delete(&self, key: &str) -> Result<(), KawooshError>;
}

pub struct InMemorySecretStore {
    secrets: RwLock<HashMap<String, String>>,
}

impl InMemorySecretStore {
    pub fn new(initial: HashMap<String, String>) -> Self {
        Self {
            secrets: RwLock::new(initial),
        }
    }
}

impl SecretStore for InMemorySecretStore {
    fn get(&self, key: &str) -> Result<Option<String>, KawooshError> {
        let store = self.secrets.read().unwrap();
        Ok(store.get(key).cloned())
    }

    fn set(&self, key: &str, value: &str) -> Result<(), KawooshError> {
        let mut store = self.secrets.write().unwrap();
        store.insert(key.to_string(), value.to_string());
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), KawooshError> {
        let mut store = self.secrets.write().unwrap();
        store.remove(key);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_get_existing_secret() {
        let store = InMemorySecretStore::new(HashMap::from([(
            "kawoosh:myapi:token".to_string(),
            "secret123".to_string(),
        )]));
        let val = store.get("kawoosh:myapi:token").unwrap();
        assert_eq!(val, Some("secret123".to_string()));
    }

    #[test]
    fn test_get_missing_secret() {
        let store = InMemorySecretStore::new(HashMap::new());
        let val = store.get("nonexistent").unwrap();
        assert_eq!(val, None);
    }

    #[test]
    fn test_set_and_get() {
        let store = InMemorySecretStore::new(HashMap::new());
        store.set("key", "value").unwrap();
        assert_eq!(store.get("key").unwrap(), Some("value".to_string()));
    }

    #[test]
    fn test_delete() {
        let store = InMemorySecretStore::new(HashMap::from([(
            "key".to_string(),
            "value".to_string(),
        )]));
        store.delete("key").unwrap();
        assert_eq!(store.get("key").unwrap(), None);
    }
}
