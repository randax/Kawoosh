use std::collections::HashMap;
use std::path::Path;

use kawoosh_core::http::HttpClient;
use kawoosh_core::keychain::InMemorySecretStore;
use kawoosh_core::loader::Workspace;
use kawoosh_core::request::Request;
use kawoosh_core::resolve::resolve_rest_request;
use kawoosh_core::runner::{run_collection, CollectionRunResult, RunOptions};
use kawoosh_core::variables::VariableResolver;

use crate::output;

pub async fn execute(
    path: &str,
    env: Option<&str>,
    continue_on_error: bool,
) -> i32 {
    let target = Path::new(path);

    let ws_root = match crate::find_workspace_root(target) {
        Some(root) => root,
        None => {
            eprintln!(
                "Error: No kawoosh.yaml found in any parent directory of {}",
                path
            );
            return 1;
        }
    };

    let workspace = match Workspace::load(&ws_root) {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("Error loading workspace: {}", e);
            return 1;
        }
    };

    let env_vars: Option<&HashMap<String, String>> =
        env.and_then(|name| {
            let found = workspace.environments.get(name);
            if found.is_none() {
                eprintln!(
                    "Warning: Environment '{}' not found. Available: {}",
                    name,
                    workspace
                        .environments
                        .keys()
                        .cloned()
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            found.map(|e| &e.variables)
        });

    let store = InMemorySecretStore::new(HashMap::new());

    let abs_target = if target.is_absolute() {
        target.to_path_buf()
    } else {
        std::env::current_dir().unwrap().join(target)
    };

    if abs_target.is_dir() {
        let collection = workspace
            .collections
            .iter()
            .find(|c| c.path == abs_target);

        match collection {
            Some(col) => {
                eprintln!(
                    "Running collection: {} ({} requests)\n",
                    col.config.name,
                    col.requests.len()
                );
                let client = HttpClient::new();
                let result = match run_collection(
                    col,
                    &workspace.config,
                    env_vars,
                    &store,
                    &client,
                    &RunOptions { continue_on_error },
                )
                .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("Error running collection: {}", e);
                        return 1;
                    }
                };

                print_collection_output(&result);

                if result.success { 0 } else { 1 }
            }
            None => {
                eprintln!(
                    "Error: Directory is not a known collection: {}",
                    path
                );
                1
            }
        }
    } else if abs_target.is_file() {
        let content = match std::fs::read_to_string(&abs_target) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("Error reading file: {}", e);
                return 1;
            }
        };

        let request = match Request::from_yaml(&content) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Error parsing request: {}", e);
                return 1;
            }
        };

        match request {
            Request::Rest(rest_req) => {
                let mut all_vars = workspace.config.variables.clone();
                if let Some(ev) = env_vars {
                    for (k, v) in ev {
                        all_vars.insert(k.clone(), v.clone());
                    }
                }
                let resolver = VariableResolver::new(&all_vars, None);

                let resolved =
                    match resolve_rest_request(&rest_req, &resolver) {
                        Ok(r) => r,
                        Err(e) => {
                            eprintln!("Error resolving variables: {}", e);
                            return 1;
                        }
                    };

                output::print_request_line(&resolved.method, &resolved.url);

                let client = HttpClient::new();
                let response = match client.send_rest(&resolved).await {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("Error sending request: {}", e);
                        return 1;
                    }
                };

                output::print_response_summary(&response);
                output::print_response_headers(&response);
                output::print_response_body(&response);

                if let Some(after) = &rest_req.after_response {
                    match kawoosh_core::extraction::process_after_response(
                        after, &response,
                    ) {
                        Ok(extraction) => {
                            eprintln!();
                            output::print_extraction(&extraction);
                            if !extraction.assertions_passed {
                                return 1;
                            }
                        }
                        Err(e) => {
                            eprintln!("Error processing response: {}", e);
                            return 1;
                        }
                    }
                }

                0
            }
            _ => {
                eprintln!("Only REST requests are supported in CLI mode");
                1
            }
        }
    } else {
        eprintln!("Error: Path does not exist: {}", path);
        1
    }
}

fn print_collection_output(result: &CollectionRunResult) {
    let total = result.results.len();
    for (i, run_result) in result.results.iter().enumerate() {
        eprintln!(
            "[{}/{}] {}",
            i + 1,
            total,
            run_result.request_name
        );
        output::print_response_summary(&run_result.response);
        if let Some(extraction) = &run_result.extraction {
            output::print_extraction(extraction);
        }
        eprintln!();
    }

    output::print_collection_results(&result.results, result.success);
}
