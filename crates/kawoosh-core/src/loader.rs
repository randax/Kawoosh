use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::collection::CollectionConfig;
use crate::environment::Environment;
use crate::errors::KawooshError;
use crate::request::Request;
use crate::workspace::WorkspaceConfig;

#[derive(Debug)]
pub struct Workspace {
    pub config: WorkspaceConfig,
    pub environments: HashMap<String, Environment>,
    pub collections: Vec<Collection>,
    pub root: PathBuf,
}

#[derive(Debug)]
pub struct Collection {
    pub config: CollectionConfig,
    pub requests: Vec<(String, Request)>,
    pub path: PathBuf,
}

impl Workspace {
    pub fn load(path: &Path) -> Result<Self, KawooshError> {
        let workspace_file = path.join("kawoosh.yaml");
        if !workspace_file.exists() {
            return Err(KawooshError::WorkspaceNotFound(
                path.display().to_string(),
            ));
        }

        let config: WorkspaceConfig =
            serde_yaml::from_str(&std::fs::read_to_string(&workspace_file)?)?;

        let environments = Self::load_environments(path)?;
        let collections = Self::load_collections(path)?;

        Ok(Workspace {
            config,
            environments,
            collections,
            root: path.to_path_buf(),
        })
    }

    fn load_environments(
        root: &Path,
    ) -> Result<HashMap<String, Environment>, KawooshError> {
        let mut environments = HashMap::new();
        let env_dir = root.join("environments");
        if !env_dir.exists() {
            return Ok(environments);
        }

        for entry in std::fs::read_dir(&env_dir)? {
            let entry = entry?;
            let file_path = entry.path();
            let is_yaml = file_path
                .extension()
                .map_or(false, |e| e == "yaml" || e == "yml");
            if !is_yaml {
                continue;
            }
            let env: Environment =
                serde_yaml::from_str(&std::fs::read_to_string(&file_path)?)?;
            let stem = file_path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .to_string();
            environments.insert(stem, env);
        }

        Ok(environments)
    }

    fn load_collections(
        root: &Path,
    ) -> Result<Vec<Collection>, KawooshError> {
        let mut collections = Vec::new();
        let col_dir = root.join("collections");
        if !col_dir.exists() {
            return Ok(collections);
        }

        let mut entries: Vec<_> = std::fs::read_dir(&col_dir)?
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_dir())
            .collect();
        entries.sort_by_key(|e| e.file_name());

        for entry in entries {
            let col = Self::load_collection(&entry.path())?;
            collections.push(col);
        }

        Ok(collections)
    }

    fn load_collection(path: &Path) -> Result<Collection, KawooshError> {
        let config_file = path.join("collection.yaml");
        let config: CollectionConfig = if config_file.exists() {
            serde_yaml::from_str(&std::fs::read_to_string(&config_file)?)?
        } else {
            CollectionConfig {
                name: path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_string(),
                auth: None,
            }
        };

        let mut request_entries: Vec<_> = std::fs::read_dir(path)?
            .filter_map(|e| e.ok())
            .filter(|e| {
                let p = e.path();
                let is_yaml = p
                    .extension()
                    .map_or(false, |ext| ext == "yaml" || ext == "yml");
                let name = e.file_name().to_string_lossy().to_string();
                is_yaml && name != "collection.yaml" && name != "collection.yml"
            })
            .collect();
        request_entries.sort_by_key(|e| e.file_name());

        let mut requests = Vec::new();
        for entry in request_entries {
            let file_path = entry.path();
            let file_name =
                file_path.file_name().unwrap().to_string_lossy().to_string();
            let content = std::fs::read_to_string(&file_path)?;
            let request = Request::from_yaml(&content)?;
            requests.push((file_name, request));
        }

        Ok(Collection {
            config,
            requests,
            path: path.to_path_buf(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn write_fixture(dir: &std::path::Path) {
        // kawoosh.yaml
        fs::write(
            dir.join("kawoosh.yaml"),
            r#"
name: Test API
schema_version: 1
variables:
  base_url: "http://localhost:3000"
"#,
        )
        .unwrap();

        // environments/
        let env_dir = dir.join("environments");
        fs::create_dir_all(&env_dir).unwrap();
        fs::write(
            env_dir.join("dev.yaml"),
            r#"
name: Development
variables:
  base_url: "http://localhost:4000"
"#,
        )
        .unwrap();
        fs::write(
            env_dir.join("prod.yaml"),
            r#"
name: Production
variables:
  base_url: "https://api.example.com"
"#,
        )
        .unwrap();

        // collections/users/
        let users_dir = dir.join("collections").join("users");
        fs::create_dir_all(&users_dir).unwrap();
        fs::write(
            users_dir.join("collection.yaml"),
            "name: Users\n",
        )
        .unwrap();
        fs::write(
            users_dir.join("get-users.yaml"),
            r#"
name: Get Users
method: GET
url: "{{base_url}}/users"
"#,
        )
        .unwrap();
        fs::write(
            users_dir.join("create-user.yaml"),
            r#"
name: Create User
method: POST
url: "{{base_url}}/users"
"#,
        )
        .unwrap();
    }

    #[test]
    fn test_load_workspace_config() {
        let tmp = TempDir::new().unwrap();
        write_fixture(tmp.path());
        let ws = Workspace::load(tmp.path()).unwrap();
        assert_eq!(ws.config.name, "Test API");
        assert_eq!(ws.config.schema_version, 1);
    }

    #[test]
    fn test_load_environments() {
        let tmp = TempDir::new().unwrap();
        write_fixture(tmp.path());
        let ws = Workspace::load(tmp.path()).unwrap();
        assert_eq!(ws.environments.len(), 2);
        assert!(ws.environments.contains_key("dev"));
        assert!(ws.environments.contains_key("prod"));
        assert_eq!(ws.environments["dev"].name, "Development");
    }

    #[test]
    fn test_load_collections() {
        let tmp = TempDir::new().unwrap();
        write_fixture(tmp.path());
        let ws = Workspace::load(tmp.path()).unwrap();
        assert_eq!(ws.collections.len(), 1);
        assert_eq!(ws.collections[0].config.name, "Users");
    }

    #[test]
    fn test_load_requests_sorted_alphabetically() {
        let tmp = TempDir::new().unwrap();
        write_fixture(tmp.path());
        let ws = Workspace::load(tmp.path()).unwrap();
        let requests = &ws.collections[0].requests;
        assert_eq!(requests.len(), 2);
        // create-user.yaml sorts before get-users.yaml
        assert_eq!(requests[0].0, "create-user.yaml");
        assert_eq!(requests[1].0, "get-users.yaml");
    }

    #[test]
    fn test_load_no_kawoosh_yaml_errors() {
        let tmp = TempDir::new().unwrap();
        let result = Workspace::load(tmp.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Workspace not found"));
    }

    #[test]
    fn test_load_no_environments_dir_ok() {
        let tmp = TempDir::new().unwrap();
        std::fs::write(
            tmp.path().join("kawoosh.yaml"),
            "name: Minimal\nschema_version: 1\n",
        )
        .unwrap();
        let ws = Workspace::load(tmp.path()).unwrap();
        assert!(ws.environments.is_empty());
        assert!(ws.collections.is_empty());
    }

    #[test]
    fn test_load_collection_without_config_uses_dir_name() {
        let tmp = TempDir::new().unwrap();
        std::fs::write(
            tmp.path().join("kawoosh.yaml"),
            "name: Test\nschema_version: 1\n",
        )
        .unwrap();
        let col_dir = tmp.path().join("collections").join("misc");
        std::fs::create_dir_all(&col_dir).unwrap();
        std::fs::write(
            col_dir.join("ping.yaml"),
            "name: Ping\nmethod: GET\nurl: http://localhost/ping\n",
        )
        .unwrap();
        let ws = Workspace::load(tmp.path()).unwrap();
        assert_eq!(ws.collections[0].config.name, "misc");
    }
}
