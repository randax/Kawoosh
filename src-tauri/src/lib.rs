use std::collections::HashMap;
use std::sync::Mutex;

use kawoosh_core::graphql::execute_graphql;
use kawoosh_core::http::HttpClient;
use kawoosh_core::loader::Workspace;
use kawoosh_core::request::{Request, RequestBody, RestRequest};
use kawoosh_core::resolve::{resolve_graphql_request, resolve_rest_request};
use kawoosh_core::variables::VariableResolver;
use serde::{Deserialize, Serialize};
use tauri::State;

struct AppState {
    workspace: Mutex<Option<Workspace>>,
    client: HttpClient,
}

#[derive(Deserialize)]
struct AdHocHeader {
    name: String,
    value: String,
}

#[derive(Serialize)]
struct WorkspaceInfo {
    name: String,
    environments: Vec<String>,
    collections: Vec<CollectionInfo>,
}

#[derive(Serialize)]
struct CollectionInfo {
    name: String,
    requests: Vec<RequestInfo>,
}

#[derive(Serialize)]
struct RequestInfo {
    name: String,
    request_type: String,
    method: Option<String>,
    url: String,
}

#[derive(Serialize)]
struct ResponseInfo {
    status: u16,
    status_text: String,
    headers: HashMap<String, String>,
    body: String,
    duration_ms: u64,
    body_size: usize,
}

#[tauri::command]
fn load_workspace(path: String, state: State<AppState>) -> Result<WorkspaceInfo, String> {
    let ws = Workspace::load(std::path::Path::new(&path)).map_err(|e| e.to_string())?;

    let info = WorkspaceInfo {
        name: ws.config.name.clone(),
        environments: ws.environments.keys().cloned().collect(),
        collections: ws
            .collections
            .iter()
            .map(|col| CollectionInfo {
                name: col.config.name.clone(),
                requests: col
                    .requests
                    .iter()
                    .map(|(_, req)| match req {
                        Request::Rest(r) => RequestInfo {
                            name: r.name.clone(),
                            request_type: "REST".to_string(),
                            method: Some(r.method.clone()),
                            url: r.url.clone(),
                        },
                        Request::GraphQl(r) => RequestInfo {
                            name: r.name.clone(),
                            request_type: "GraphQL".to_string(),
                            method: None,
                            url: r.url.clone(),
                        },
                        Request::WebSocket(r) => RequestInfo {
                            name: r.name.clone(),
                            request_type: "WebSocket".to_string(),
                            method: None,
                            url: r.url.clone(),
                        },
                    })
                    .collect(),
            })
            .collect(),
    };

    *state.workspace.lock().unwrap() = Some(ws);
    Ok(info)
}

#[tauri::command]
async fn send_request(
    collection_index: usize,
    request_index: usize,
    env: Option<String>,
    state: State<'_, AppState>,
) -> Result<ResponseInfo, String> {
    // Extract everything we need from the lock, then drop it before any .await
    let (request, resolver) = {
        let ws_guard = state.workspace.lock().unwrap();
        let ws = ws_guard.as_ref().ok_or("No workspace loaded")?;

        let collection = ws
            .collections
            .get(collection_index)
            .ok_or("Collection not found")?;
        let (_, request) = collection
            .requests
            .get(request_index)
            .ok_or("Request not found")?;

        let env_vars = env
            .as_ref()
            .and_then(|name| ws.environments.get(name).map(|e| &e.variables));

        let resolver = VariableResolver::new(&ws.config.variables, env_vars);
        let request = request.clone();

        (request, resolver)
    }; // MutexGuard dropped here — before any .await

    let response = match &request {
        Request::Rest(rest_req) => {
            let resolved =
                resolve_rest_request(rest_req, &resolver).map_err(|e| e.to_string())?;
            state
                .client
                .send_rest(&resolved)
                .await
                .map_err(|e| e.to_string())?
        }
        Request::GraphQl(gql_req) => {
            let resolved =
                resolve_graphql_request(gql_req, &resolver).map_err(|e| e.to_string())?;
            execute_graphql(&state.client, &resolved)
                .await
                .map_err(|e| e.to_string())?
        }
        Request::WebSocket(_) => {
            return Err("WebSocket not supported in GUI yet".to_string());
        }
    };

    let body = response
        .body
        .as_text()
        .map(|t| {
            serde_json::from_str::<serde_json::Value>(t)
                .ok()
                .and_then(|v| serde_json::to_string_pretty(&v).ok())
                .unwrap_or_else(|| t.to_string())
        })
        .unwrap_or_else(|| format!("({} bytes binary)", response.body_size()));

    let body_size = response.body_size();
    let duration_ms = response.duration.as_millis() as u64;

    Ok(ResponseInfo {
        status: response.status,
        status_text: response.status_text,
        headers: response.headers,
        body,
        duration_ms,
        body_size,
    })
}

#[tauri::command]
async fn send_adhoc_request(
    method: String,
    url: String,
    headers: Vec<AdHocHeader>,
    body: Option<String>,
    body_type: Option<String>,
    state: State<'_, AppState>,
) -> Result<ResponseInfo, String> {
    let header_map: HashMap<String, String> = headers
        .into_iter()
        .filter(|h| !h.name.is_empty())
        .map(|h| (h.name, h.value))
        .collect();

    let request_body = match (body, body_type) {
        (Some(content), Some(bt)) if !content.is_empty() => {
            let yaml_content = if bt == "json" {
                let json_val: serde_json::Value =
                    serde_json::from_str(&content).map_err(|e| format!("Invalid JSON body: {}", e))?;
                serde_yaml::to_value(&json_val).map_err(|e| format!("Body conversion error: {}", e))?
            } else {
                serde_yaml::Value::String(content)
            };
            Some(RequestBody {
                body_type: bt,
                content: yaml_content,
            })
        }
        _ => None,
    };

    let rest_req = RestRequest {
        name: "Ad-hoc request".to_string(),
        method: method.to_uppercase(),
        url,
        headers: header_map,
        body: request_body,
        auth: None,
        after_response: None,
    };

    let response = state
        .client
        .send_rest(&rest_req)
        .await
        .map_err(|e| e.to_string())?;

    let body_text = response
        .body
        .as_text()
        .map(|t| {
            serde_json::from_str::<serde_json::Value>(t)
                .ok()
                .and_then(|v| serde_json::to_string_pretty(&v).ok())
                .unwrap_or_else(|| t.to_string())
        })
        .unwrap_or_else(|| format!("({} bytes binary)", response.body_size()));

    let body_size = response.body_size();
    let duration_ms = response.duration.as_millis() as u64;

    Ok(ResponseInfo {
        status: response.status,
        status_text: response.status_text,
        headers: response.headers,
        body: body_text,
        duration_ms,
        body_size,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            workspace: Mutex::new(None),
            client: HttpClient::new(),
        })
        .invoke_handler(tauri::generate_handler![
            load_workspace,
            send_request,
            send_adhoc_request,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
