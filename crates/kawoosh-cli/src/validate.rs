use kawoosh_core::loader::Workspace;

pub fn execute(path: Option<&str>) -> i32 {
    let ws_path = match path {
        Some(p) => std::path::PathBuf::from(p),
        None => match std::env::current_dir() {
            Ok(d) => d,
            Err(e) => {
                eprintln!("Error: cannot determine current directory: {}", e);
                return 1;
            }
        },
    };

    let ws_root = if ws_path.join("kawoosh.yaml").exists() {
        ws_path
    } else {
        match crate::find_workspace_root(&ws_path) {
            Some(root) => root,
            None => {
                eprintln!(
                    "Error: No kawoosh.yaml found in {} or any parent directory",
                    ws_path.display()
                );
                return 1;
            }
        }
    };

    eprintln!("Validating workspace at: {}", ws_root.display());

    match Workspace::load(&ws_root) {
        Ok(workspace) => {
            eprintln!("  Workspace: {}", workspace.config.name);
            eprintln!(
                "  Schema version: {}",
                workspace.config.schema_version
            );
            eprintln!(
                "  Environments: {}",
                if workspace.environments.is_empty() {
                    "none".to_string()
                } else {
                    workspace
                        .environments
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            );
            eprintln!(
                "  Collections: {}",
                if workspace.collections.is_empty() {
                    "none".to_string()
                } else {
                    workspace
                        .collections
                        .iter()
                        .map(|c| {
                            format!(
                                "{} ({} requests)",
                                c.config.name,
                                c.requests.len()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                }
            );
            eprintln!();
            eprintln!("Workspace is valid.");
            0
        }
        Err(e) => {
            eprintln!("  Validation failed: {}", e);
            1
        }
    }
}
