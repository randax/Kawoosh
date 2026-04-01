<script lang="ts">
  import { loadWorkspace, sendRequest } from "./lib/api";
  import type { WorkspaceInfo, ResponseInfo } from "./lib/types";
  import Sidebar from "./lib/Sidebar.svelte";
  import RequestDetail from "./lib/RequestDetail.svelte";
  import ResponseViewer from "./lib/ResponseViewer.svelte";

  let workspace: WorkspaceInfo | null = $state(null);
  let selectedCollection = $state(0);
  let selectedRequest = $state(0);
  let selectedEnv: string | null = $state(null);
  let response: ResponseInfo | null = $state(null);
  let loading = $state(false);
  let error: string | null = $state(null);
  let workspacePath = $state("");

  let currentRequest = $derived(
    workspace?.collections[selectedCollection]?.requests[selectedRequest] ?? null
  );

  async function handleLoadWorkspace() {
    if (!workspacePath.trim()) return;
    try {
      error = null;
      workspace = await loadWorkspace(workspacePath);
      selectedCollection = 0;
      selectedRequest = 0;
      response = null;
    } catch (e) {
      error = String(e);
    }
  }

  function handleSelect(ci: number, ri: number) {
    selectedCollection = ci;
    selectedRequest = ri;
    response = null;
    error = null;
  }

  async function handleSend() {
    if (!workspace) return;
    loading = true;
    error = null;
    response = null;
    try {
      response = await sendRequest(
        selectedCollection,
        selectedRequest,
        selectedEnv ?? undefined
      );
    } catch (e) {
      error = String(e);
    }
    loading = false;
  }
</script>

<div class="app">
  {#if workspace}
    <div class="layout">
      <div class="sidebar-container">
        <Sidebar
          {workspace}
          {selectedCollection}
          {selectedRequest}
          onselect={handleSelect}
        />
      </div>
      <div class="main-panel">
        <div class="toolbar">
          {#if workspace.environments.length > 0}
            <select bind:value={selectedEnv}>
              <option value={null}>No environment</option>
              {#each workspace.environments as env}
                <option value={env}>{env}</option>
              {/each}
            </select>
          {/if}
          <button class="send-btn" onclick={handleSend} disabled={loading}>
            {loading ? "Sending..." : "Send"}
          </button>
        </div>
        {#if currentRequest}
          <RequestDetail request={currentRequest} />
        {/if}
        <div class="response-container">
          <ResponseViewer {response} {loading} {error} />
        </div>
      </div>
    </div>
  {:else}
    <div class="welcome">
      <h1>Kawoosh</h1>
      <p>Open a workspace to get started</p>
      <div class="open-form">
        <input
          type="text"
          bind:value={workspacePath}
          placeholder="Path to workspace directory"
          onkeydown={(e) => e.key === "Enter" && handleLoadWorkspace()}
        />
        <button onclick={handleLoadWorkspace}>Open</button>
      </div>
      {#if error}
        <p class="error">{error}</p>
      {/if}
    </div>
  {/if}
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
    padding: 8px 20px;
    border-radius: 4px;
    cursor: pointer;
    font-weight: 600;
    font-size: 13px;
  }
  .send-btn:hover { background: #1976d2; }
  .send-btn:disabled { opacity: 0.5; cursor: not-allowed; }
  .response-container { flex: 1; overflow-y: auto; border-top: 1px solid #2a2a2a; }
  .welcome {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100vh;
    gap: 12px;
  }
  .welcome h1 { font-size: 32px; color: #6ec6ff; margin: 0; }
  .welcome p { color: #888; margin: 0; }
  .open-form { display: flex; gap: 8px; margin-top: 16px; }
  .open-form input {
    background: #222;
    color: #ccc;
    border: 1px solid #333;
    padding: 8px 12px;
    border-radius: 4px;
    width: 400px;
    font-size: 14px;
  }
  .open-form button {
    background: #1565c0;
    color: white;
    border: none;
    padding: 8px 20px;
    border-radius: 4px;
    cursor: pointer;
    font-weight: 600;
  }
  .error { color: #f44336; }
</style>
