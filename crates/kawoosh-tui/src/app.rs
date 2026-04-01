use std::collections::HashMap;

use kawoosh_core::graphql::execute_graphql;
use kawoosh_core::http::HttpClient;
use kawoosh_core::keychain::InMemorySecretStore;
use kawoosh_core::loader::Workspace;
use kawoosh_core::request::Request;
use kawoosh_core::resolve::{resolve_graphql_request, resolve_rest_request};
use kawoosh_core::response::HttpResponse;
use kawoosh_core::variables::VariableResolver;

#[derive(Debug, Clone, PartialEq)]
pub enum Panel {
    Sidebar,
    Detail,
}

pub struct App {
    pub workspace: Workspace,
    pub selected_collection: usize,
    pub selected_request: usize,
    pub active_panel: Panel,
    pub response: Option<HttpResponse>,
    pub error: Option<String>,
    pub sending: bool,
    pub should_quit: bool,
    pub env_name: Option<String>,
    pub scroll_offset: u16,
    client: HttpClient,
    store: InMemorySecretStore,
}

#[derive(Debug)]
pub enum SidebarEntry {
    Collection { name: String, index: usize },
    Request { name: String, collection_index: usize, request_index: usize },
}

impl App {
    pub fn new(workspace: Workspace, env_name: Option<String>) -> Self {
        Self {
            workspace,
            selected_collection: 0,
            selected_request: 0,
            active_panel: Panel::Sidebar,
            response: None,
            error: None,
            sending: false,
            should_quit: false,
            env_name,
            scroll_offset: 0,
            client: HttpClient::new(),
            store: InMemorySecretStore::new(HashMap::new()),
        }
    }

    pub fn sidebar_entries(&self) -> Vec<SidebarEntry> {
        let mut entries = Vec::new();
        for (ci, col) in self.workspace.collections.iter().enumerate() {
            entries.push(SidebarEntry::Collection {
                name: col.config.name.clone(),
                index: ci,
            });
            for (ri, (filename, _)) in col.requests.iter().enumerate() {
                let name = filename
                    .strip_suffix(".yaml")
                    .or_else(|| filename.strip_suffix(".yml"))
                    .unwrap_or(filename);
                entries.push(SidebarEntry::Request {
                    name: name.to_string(),
                    collection_index: ci,
                    request_index: ri,
                });
            }
        }
        entries
    }

    pub fn selected_sidebar_index(&self) -> usize {
        let mut index = 0;
        for (ci, col) in self.workspace.collections.iter().enumerate() {
            if ci == self.selected_collection {
                return index + 1 + self.selected_request;
            }
            index += 1 + col.requests.len();
        }
        0
    }

    pub fn current_request(&self) -> Option<&Request> {
        self.workspace
            .collections
            .get(self.selected_collection)
            .and_then(|col| {
                col.requests
                    .get(self.selected_request)
                    .map(|(_, req)| req)
            })
    }

    pub fn move_up(&mut self) {
        if self.selected_request > 0 {
            self.selected_request -= 1;
        } else if self.selected_collection > 0 {
            self.selected_collection -= 1;
            let col = &self.workspace.collections[self.selected_collection];
            self.selected_request = col.requests.len().saturating_sub(1);
        }
        self.scroll_offset = 0;
    }

    pub fn move_down(&mut self) {
        if let Some(col) = self.workspace.collections.get(self.selected_collection) {
            if self.selected_request + 1 < col.requests.len() {
                self.selected_request += 1;
            } else if self.selected_collection + 1 < self.workspace.collections.len() {
                self.selected_collection += 1;
                self.selected_request = 0;
            }
        }
        self.scroll_offset = 0;
    }

    pub fn scroll_up(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_sub(3);
    }

    pub fn scroll_down(&mut self) {
        self.scroll_offset = self.scroll_offset.saturating_add(3);
    }

    pub fn toggle_panel(&mut self) {
        self.active_panel = match self.active_panel {
            Panel::Sidebar => Panel::Detail,
            Panel::Detail => Panel::Sidebar,
        };
    }

    pub async fn send_request(&mut self) {
        self.sending = true;
        self.response = None;
        self.error = None;
        self.scroll_offset = 0;

        let env_vars = self.env_name.as_ref().and_then(|name| {
            self.workspace
                .environments
                .get(name)
                .map(|e| &e.variables)
        });

        let request = match self.current_request() {
            Some(r) => r.clone(),
            None => {
                self.error = Some("No request selected".to_string());
                self.sending = false;
                return;
            }
        };

        let mut all_vars = self.workspace.config.variables.clone();
        if let Some(ev) = env_vars {
            for (k, v) in ev {
                all_vars.insert(k.clone(), v.clone());
            }
        }
        let resolver = VariableResolver::new(&all_vars, None);

        let result = match &request {
            Request::Rest(rest_req) => {
                match resolve_rest_request(rest_req, &resolver) {
                    Ok(resolved) => self.client.send_rest(&resolved).await,
                    Err(e) => {
                        self.error = Some(format!("Variable resolution error: {}", e));
                        self.sending = false;
                        return;
                    }
                }
            }
            Request::GraphQl(gql_req) => {
                match resolve_graphql_request(gql_req, &resolver) {
                    Ok(resolved) => execute_graphql(&self.client, &resolved).await,
                    Err(e) => {
                        self.error = Some(format!("Variable resolution error: {}", e));
                        self.sending = false;
                        return;
                    }
                }
            }
            Request::WebSocket(_) => {
                self.error = Some("WebSocket not supported in TUI yet".to_string());
                self.sending = false;
                return;
            }
        };

        match result {
            Ok(resp) => self.response = Some(resp),
            Err(e) => self.error = Some(format!("Request failed: {}", e)),
        }
        self.sending = false;
    }
}
