<script lang="ts">
  import type { RequestInfo } from "./types";

  interface Props {
    request: RequestInfo;
  }

  let { request }: Props = $props();
</script>

<div class="request-detail">
  <div class="method-url">
    {#if request.method}
      <span class="method">{request.method}</span>
    {:else}
      <span class="method graphql">{request.request_type}</span>
    {/if}
    <span class="url">{request.url}</span>
  </div>
</div>

<style>
  .request-detail { padding: 16px; }
  .method-url {
    display: flex;
    align-items: center;
    gap: 12px;
    font-family: monospace;
  }
  .method { font-weight: 700; font-size: 14px; color: #4caf50; }
  .method.graphql { color: #e91e63; }
  .url { color: #ccc; font-size: 14px; word-break: break-all; }
</style>
