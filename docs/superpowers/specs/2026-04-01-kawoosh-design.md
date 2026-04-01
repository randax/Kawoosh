# Kawoosh Design Spec

An open-source, lightweight alternative to Postman for API testing. REST (full), GraphQL (full with introspection and auto-complete), and WebSocket (minimal). File-based workspaces shared via git. macOS-native GUI via Tauri + Svelte, CLI runner and interactive TUI via Rust + Ratatui.

## Motivation

Postman has grown bloated with AI tools, mock servers, monitoring, and UX degradation. Kawoosh focuses exclusively on composing, sending, and inspecting API requests — nothing else.

## Tech Stack

- **Core engine:** Rust crate (`kawoosh-core`)
- **GUI:** Tauri 2 + Svelte (TypeScript) — renders in native webview
- **CLI:** Rust binary using clap — non-interactive runner for CI/scripts
- **TUI:** Rust binary using Ratatui — interactive terminal explorer
- **HTTP:** reqwest (REST, GraphQL), tokio-tungstenite (WebSocket)
- **License:** MIT

## Architecture

Three frontends share a single Rust core:

```
┌─────────────┐  ┌─────────────┐  ┌─────────────┐
│  Tauri App  │  │   CLI       │  │   TUI       │
│  (Svelte)   │  │  (clap)     │  │ (Ratatui)   │
└──────┬──────┘  └──────┬──────┘  └──────┬──────┘
       │                │                │
       └────────┬───────┴────────┬───────┘
                │                │
         ┌──────┴──────┐  ┌─────┴──────┐
         │ kawoosh-core│  │ kawoosh-ui │
         │   (Rust)    │  │  (Svelte)  │
         └─────────────┘  └────────────┘
```

**`kawoosh-core`** contains all business logic: YAML parsing, HTTP execution, auth flows, variable resolution, response extraction, keychain integration.

**`kawoosh-ui`** is the Svelte frontend rendered in the Tauri webview. It calls the core via Tauri IPC commands.

**`kawoosh-cli`** is the Rust binary providing two entry points:
- `kawoosh run <request|collection> --env <env>` — non-interactive execution
- `kawoosh tui` — launches the Ratatui interactive explorer
- `kawoosh validate` — checks workspace files for errors
- `kawoosh auth setup` — walks through credential setup for a cloned workspace

## Cargo Workspace Structure

```
kawoosh/
  Cargo.toml                  # workspace root
  crates/
    kawoosh-core/             # engine: parsing, HTTP, auth, extraction
    kawoosh-cli/              # binary: clap args, output formatting
    kawoosh-tui/              # binary: ratatui interface
  src-tauri/                  # Tauri backend: IPC commands wrapping core
  src/                        # Svelte frontend
  package.json                # Svelte + Tauri dev dependencies
```

### `kawoosh-core` Modules

- `workspace` — parse and validate `kawoosh.yaml`, resolve workspace structure
- `environment` — parse env files, variable merging logic
- `collection` — parse collection configs and request files
- `variables` — two-level resolution engine, `{{var}}` interpolation
- `http` — REST and GraphQL execution via reqwest
- `websocket` — WebSocket connections via tokio-tungstenite
- `auth` — auth type implementations, OAuth2 flow, token refresh
- `keychain` — cross-platform secret storage abstraction (macOS Keychain via security-framework, libsecret on Linux)
- `extraction` — JSONPath evaluation, assertion engine
- `runner` — collection execution: sequencing, variable carry-forward, assertion handling
- `errors` — unified error types

## Data Model

### Workspace Directory Structure

```
my-api-workspace/
  kawoosh.yaml              # workspace config: name, default auth, variables
  environments/
    dev.yaml                 # environment-specific variable overrides
    staging.yaml
    prod.yaml
  collections/
    auth/
      collection.yaml        # collection config: auth override, variables
      login.yaml
      refresh-token.yaml
    users/
      collection.yaml
      list-users.yaml
      create-user.yaml
      get-user-by-id.yaml
```

### File Formats

All files are YAML. No custom DSL, no custom file extensions.

Request type detection: if a file has a `graphql` key, it's a GraphQL request (always POST, method field is omitted). If it has `type: websocket`, it's a WebSocket request. Otherwise it's a REST request and `method` is required.

**Workspace config (`kawoosh.yaml`):**

```yaml
name: My API
schema_version: 1            # Kawoosh YAML schema version for forward compatibility
variables:
  base_url: "http://localhost:3000"
  api_version: "v1"
auth:
  type: bearer
  token_ref: "kawoosh:my-api:access_token"
```

**Environment file (`environments/dev.yaml`):**

```yaml
name: Development
variables:
  base_url: "http://localhost:3000"
  debug: "true"
```

**Collection config (`collections/users/collection.yaml`):**

```yaml
name: Users
auth:
  type: api_key
  key_name: "X-API-Key"
  in: header
  key_ref: "kawoosh:my-api:api_key"
```

**REST request file:**

```yaml
name: Create User
method: POST
url: "{{base_url}}/api/{{api_version}}/users"
headers:
  Content-Type: application/json
body:
  type: json
  content:
    name: "Jane Doe"
    email: "jane@example.com"
after_response:
  extract:
    user_id: "$.data.id"
  assert:
    status: 201
    body: "$.data.email == 'jane@example.com'"
```

**GraphQL request file:**

```yaml
name: Get User
url: "{{base_url}}/graphql"
graphql:
  query: |
    query GetUser($id: ID!) {
      user(id: $id) {
        id
        name
        email
      }
    }
  variables:
    id: "{{user_id}}"
```

**WebSocket request file:**

```yaml
name: Live Feed
type: websocket
url: "ws://{{base_url}}/feed"
headers:
  Authorization: "Bearer {{access_token}}"
```

## Variables

Two-level resolution: **environment overrides workspace**.

- Workspace variables are defined in `kawoosh.yaml`
- Environment variables are defined in `environments/<env>.yaml`
- When an environment is active, its variables override workspace variables of the same name
- Variables are referenced as `{{variable_name}}` in URLs, headers, body content, and auth config
- No collection-level or request-level variable definitions — keep it simple

## Authentication

Auth can be configured at three levels. Most specific wins:

```
request auth > collection auth > workspace auth
```

### Supported Auth Types

| Type | YAML config fields | Secrets in keychain |
|---|---|---|
| Basic | `type: basic`, `username` | Password |
| Bearer | `type: bearer` | Token |
| API Key | `type: api_key`, `key_name`, `in: header\|query` | Key value |
| OAuth2 | `type: oauth2`, `token_url`, `client_id`, `scopes`, `grant_type` | Client secret, access token, refresh token |

### Secret Storage

Secrets never appear in YAML files. YAML contains a keychain reference (`token_ref`, `key_ref`, `password_ref`). Actual values are stored in the system keychain using namespaced keys: `kawoosh:<workspace>:<key>`.

### OAuth2 Flow

1. Check keychain for valid access token — use it if present and not expired
2. Token expired — use refresh token to get a new one, store updated tokens in keychain
3. No refresh token — initiate authorization:
   - **GUI:** Opens system browser for OAuth consent, listens on local callback
   - **CLI/TUI:** Prints auth URL, listens on local callback server

### Shared Workspace Credential Setup

When a user clones a workspace from git, they run `kawoosh auth setup` which reads the auth config from YAML files and prompts for each required secret, storing them in the local keychain.

## Response Handling

### Display

- Status code, status text, response time displayed for every response
- Headers shown as key-value list
- Body rendering by content type:
  - **JSON:** Syntax highlighted + collapsible tree view
  - **HTML/XML:** Syntax highlighted
  - **Images:** Rendered inline (GUI only; TUI shows metadata)
  - **Other text:** Plain display
- **Size threshold:** Bodies under 5MB render in full. Over 5MB shows metadata and prompts to save to file
- **Binary content-types:** Always save to file, never attempt to display

### Response Extraction

```yaml
after_response:
  extract:
    user_id: "$.data.id"
    token: "$.headers.X-Auth-Token"
  assert:
    status: 200
    body: "$.data.active == true"
```

- `extract` uses JSONPath for body fields, `$.headers.<name>` for response headers
- Extracted variables are available to subsequent requests when running a collection
- `assert` supports status code checks and JSONPath boolean expressions
- CLI exits with non-zero status code on any assertion failure

### Collection Runner

- Executes requests in alphabetical filename order within a collection directory
- Extracted variables carry forward between requests
- Stops on first assertion failure by default
- `--continue-on-error` flag overrides to run all requests regardless

## Protocol Scope (v1)

### REST — Full

- All HTTP verbs: GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS
- Request body types: JSON, form-data, multipart, raw text, binary
- Headers, query params, path variables
- Full response viewer with syntax highlighting and JSON tree view

### GraphQL — Full

- Query editor with syntax highlighting
- Variables pane
- Schema introspection
- Auto-complete based on introspected schema
- Response viewer same as REST

### WebSocket — Minimal

- Connect to a WS endpoint with custom headers
- Send and receive messages with a live message log
- Disconnect
- No Socket.IO support, no auto-reconnect

## Configuration

- **Binary name:** `kawoosh`
- **Config directory:** `~/Library/Application Support/Kawoosh/` on macOS, XDG (`~/.config/kawoosh/`) on Linux
- **Workspace marker:** `kawoosh.yaml` at directory root identifies a Kawoosh workspace
- **File extension:** Standard `.yaml` — no custom extensions
