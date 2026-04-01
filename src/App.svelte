<script lang="ts">
  import { loadWorkspace, sendRequest, sendAdhocRequest } from "./lib/api";
  import type { WorkspaceInfo, ResponseInfo, AdHocHeader } from "./lib/types";
  import Sidebar from "./lib/Sidebar.svelte";
  import RequestComposer from "./lib/RequestComposer.svelte";
  import ResponseViewer from "./lib/ResponseViewer.svelte";

  // Workspace state (optional)
  let workspace: WorkspaceInfo | null = $state(null);
  let selectedCollection = $state(0);
  let selectedRequest = $state(0);
  let selectedEnv: string | null = $state(null);
  let showWorkspacePanel = $state(false);
  let workspacePath = $state("");
  let workspaceError: string | null = $state(null);

  // Ad-hoc request composer state
  let method = $state("GET");
  let url = $state("");
  let headers: AdHocHeader[] = $state([]);
  let body = $state("");
  let bodyType = $state("json");

  // Response state
  let response: ResponseInfo | null = $state(null);
  let loading = $state(false);
  let error: string | null = $state(null);

  // Are we sending a workspace request or an ad-hoc one?
  let mode: "adhoc" | "workspace" = $state("adhoc");

  async function handleLoadWorkspace() {
    if (!workspacePath.trim()) return;
    try {
      workspaceError = null;
      workspace = await loadWorkspace(workspacePath);
      selectedCollection = 0;
      selectedRequest = 0;
    } catch (e) {
      workspaceError = String(e);
    }
  }

  function handleSelectWorkspaceRequest(ci: number, ri: number) {
    selectedCollection = ci;
    selectedRequest = ri;
    response = null;
    error = null;
    mode = "workspace";

    // Populate composer from workspace request
    const req = workspace?.collections[ci]?.requests[ri];
    if (req) {
      method = req.method ?? "POST";
      url = req.url;
      headers = [];
      body = "";
      bodyType = "json";
    }
  }

  function switchToAdhoc() {
    mode = "adhoc";
    response = null;
    error = null;
  }

  async function handleSend() {
    loading = true;
    error = null;
    response = null;
    try {
      if (mode === "workspace" && workspace) {
        response = await sendRequest(
          selectedCollection,
          selectedRequest,
          selectedEnv ?? undefined
        );
      } else {
        response = await sendAdhocRequest(
          method,
          url,
          headers,
          body || undefined,
          bodyType || undefined
        );
      }
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }
</script>

<div class="app">
  <div class="layout">
    {#if showWorkspacePanel}
      <div class="sidebar-container">
        {#if workspace}
          <Sidebar
            {workspace}
            {selectedCollection}
            {selectedRequest}
            onselect={handleSelectWorkspaceRequest}
          />
        {:else}
          <div class="workspace-loader">
            <h2>Open Workspace</h2>
            <input
              type="text"
              bind:value={workspacePath}
              placeholder="Path to workspace directory"
              onkeydown={(e) => e.key === "Enter" && handleLoadWorkspace()}
            />
            <button onclick={handleLoadWorkspace}>Open</button>
            {#if workspaceError}
              <p class="error">{workspaceError}</p>
            {/if}
          </div>
        {/if}
      </div>
    {/if}

    <div class="main-panel">
      <div class="toolbar">
        <button
          class="toolbar-btn"
          class:active={showWorkspacePanel}
          onclick={() => showWorkspacePanel = !showWorkspacePanel}
          title="Toggle workspace sidebar"
        >
          Collections
        </button>

        {#if mode === "workspace" && workspace}
          <button class="toolbar-btn" onclick={switchToAdhoc}>New Request</button>
          {#if workspace.environments.length > 0}
            <select bind:value={selectedEnv}>
              <option value={null}>No environment</option>
              {#each workspace.environments as env}
                <option value={env}>{env}</option>
              {/each}
            </select>
          {/if}
        {/if}

        <button
          class="send-btn"
          onclick={handleSend}
          disabled={loading || (mode === "adhoc" && !url.trim())}
        >
          {loading ? "Sending..." : "Send"}
        </button>
      </div>

      <div class="content">
        <div class="composer-area">
          <RequestComposer
            {method}
            {url}
            {headers}
            {body}
            {bodyType}
            onmethodchange={(m) => { method = m; mode = "adhoc"; }}
            onurlchange={(u) => { url = u; mode = "adhoc"; }}
            onheaderschange={(h) => { headers = h; mode = "adhoc"; }}
            onbodychange={(b) => { body = b; mode = "adhoc"; }}
            onbodytypechange={(bt) => { bodyType = bt; mode = "adhoc"; }}
          />
        </div>
        <div class="response-area">
          <ResponseViewer {response} {loading} {error} />
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  :global(body) {
    margin: 0;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    background: #0d0d0d;
    color: #e0e0e0;
  }
  .app { height: 100vh; display: flex; flex-direction: column; }
  .layout { display: flex; height: 100vh; }
  .sidebar-container { width: 280px; min-width: 200px; flex-shrink: 0; }
  .main-panel { flex: 1; display: flex; flex-direction: column; overflow: hidden; }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 16px;
    border-bottom: 1px solid #2a2a2a;
    background: #151515;
  }
  .toolbar-btn {
    background: #222;
    color: #aaa;
    border: 1px solid #333;
    padding: 6px 12px;
    border-radius: 4px;
    cursor: pointer;
    font-size: 12px;
    font-weight: 600;
  }
  .toolbar-btn:hover { background: #333; color: #fff; }
  .toolbar-btn.active { background: #1565c0; color: white; border-color: #1565c0; }
  .toolbar select {
    background: #222;
    color: #ccc;
    border: 1px solid #333;
    padding: 6px 8px;
    border-radius: 4px;
    font-size: 13px;
  }
  .send-btn {
    margin-left: auto;
    background: #1565c0;
    color: white;
    border: none;
    padding: 8px 24px;
    border-radius: 4px;
    cursor: pointer;
    font-weight: 600;
    font-size: 13px;
  }
  .send-btn:hover { background: #1976d2; }
  .send-btn:disabled { opacity: 0.5; cursor: not-allowed; }
  .content {
    flex: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .composer-area {
    border-bottom: 1px solid #2a2a2a;
    overflow-y: auto;
    max-height: 45%;
  }
  .response-area {
    flex: 1;
    overflow-y: auto;
  }
  .workspace-loader {
    padding: 16px;
    background: #1a1a1a;
    height: 100%;
    border-right: 1px solid #2a2a2a;
  }
  .workspace-loader h2 {
    font-size: 14px;
    color: #888;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin: 0 0 16px 0;
  }
  .workspace-loader input {
    width: 100%;
    background: #222;
    color: #ccc;
    border: 1px solid #333;
    padding: 8px;
    border-radius: 4px;
    font-size: 13px;
    margin-bottom: 8px;
    box-sizing: border-box;
  }
  .workspace-loader button {
    width: 100%;
    background: #1565c0;
    color: white;
    border: none;
    padding: 8px;
    border-radius: 4px;
    cursor: pointer;
    font-weight: 600;
  }
  .error { color: #f44336; font-size: 12px; }
</style>
