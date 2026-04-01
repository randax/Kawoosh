<script lang="ts">
  import type { WorkspaceInfo } from "./types";

  interface Props {
    workspace: WorkspaceInfo;
    selectedCollection: number;
    selectedRequest: number;
    onselect: (collectionIndex: number, requestIndex: number) => void;
  }

  let { workspace, selectedCollection, selectedRequest, onselect }: Props = $props();
</script>

<div class="sidebar">
  <h2>{workspace.name}</h2>
  {#each workspace.collections as collection, ci}
    <div class="collection">
      <div class="collection-name">{collection.name}</div>
      {#each collection.requests as request, ri}
        <button
          class="request-item"
          class:selected={ci === selectedCollection && ri === selectedRequest}
          onclick={() => onselect(ci, ri)}
        >
          {#if request.method}
            <span class="method method-{request.method.toLowerCase()}">{request.method}</span>
          {:else}
            <span class="method method-graphql">{request.request_type}</span>
          {/if}
          <span class="request-name">{request.name}</span>
        </button>
      {/each}
    </div>
  {/each}
</div>

<style>
  .sidebar {
    height: 100%;
    overflow-y: auto;
    padding: 12px;
    border-right: 1px solid #2a2a2a;
    background: #1a1a1a;
  }
  h2 {
    font-size: 14px;
    color: #888;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin: 0 0 16px 0;
  }
  .collection-name {
    font-size: 12px;
    font-weight: 600;
    color: #6ec6ff;
    padding: 4px 0;
    margin-top: 8px;
  }
  .request-item {
    display: flex;
    align-items: center;
    gap: 8px;
    width: 100%;
    padding: 6px 8px;
    border: none;
    border-radius: 4px;
    background: transparent;
    color: #ccc;
    cursor: pointer;
    font-size: 13px;
    text-align: left;
    font-family: inherit;
  }
  .request-item:hover { background: #2a2a2a; }
  .request-item.selected { background: #333; color: #fff; }
  .method {
    font-size: 10px;
    font-weight: 700;
    padding: 2px 4px;
    border-radius: 3px;
    min-width: 36px;
    text-align: center;
    flex-shrink: 0;
  }
  .method-get { background: #1b5e20; color: #a5d6a7; }
  .method-post { background: #e65100; color: #ffcc80; }
  .method-put { background: #0d47a1; color: #90caf9; }
  .method-patch { background: #4a148c; color: #ce93d8; }
  .method-delete { background: #b71c1c; color: #ef9a9a; }
  .method-head { background: #37474f; color: #b0bec5; }
  .method-options { background: #37474f; color: #b0bec5; }
  .method-graphql { background: #880e4f; color: #f48fb1; }
  .request-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
