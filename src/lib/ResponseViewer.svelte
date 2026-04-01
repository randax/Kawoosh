<script lang="ts">
  import type { ResponseInfo } from "./types";

  interface Props {
    response: ResponseInfo | null;
    loading: boolean;
    error: string | null;
  }

  let { response, loading, error }: Props = $props();

  function statusColor(status: number): string {
    if (status < 300) return "#4caf50";
    if (status < 400) return "#ff9800";
    return "#f44336";
  }
</script>

<div class="response-viewer">
  {#if loading}
    <div class="status-message">Sending request...</div>
  {:else if error}
    <div class="error">{error}</div>
  {:else if response}
    <div class="status-line">
      <span class="status" style="color: {statusColor(response.status)}">
        {response.status} {response.status_text}
      </span>
      <span class="timing">{response.duration_ms}ms</span>
      <span class="size">{response.body_size} bytes</span>
    </div>

    <details class="section" open>
      <summary>Headers</summary>
      <div class="headers">
        {#each Object.entries(response.headers).sort() as [key, value]}
          <div class="header-row">
            <span class="header-key">{key}:</span>
            <span class="header-value">{value}</span>
          </div>
        {/each}
      </div>
    </details>

    <details class="section" open>
      <summary>Body</summary>
      <pre class="body">{response.body}</pre>
    </details>
  {:else}
    <div class="status-message">Select a request and press Send</div>
  {/if}
</div>

<style>
  .response-viewer { padding: 16px; overflow-y: auto; height: 100%; }
  .status-line { display: flex; align-items: center; gap: 16px; margin-bottom: 16px; }
  .status { font-size: 18px; font-weight: 700; }
  .timing, .size { font-size: 13px; color: #888; }
  .section { margin-bottom: 12px; }
  .section summary { font-weight: 600; color: #aaa; cursor: pointer; padding: 4px 0; }
  .headers { padding: 8px 0; font-family: monospace; font-size: 12px; }
  .header-row { padding: 2px 0; }
  .header-key { color: #6ec6ff; }
  .header-value { color: #ccc; margin-left: 4px; }
  .body {
    background: #1a1a1a;
    border-radius: 4px;
    padding: 12px;
    overflow-x: auto;
    font-size: 12px;
    color: #ccc;
    white-space: pre-wrap;
    word-break: break-word;
  }
  .status-message { color: #666; font-style: italic; padding: 20px 0; }
  .error { color: #f44336; padding: 20px 0; }
</style>
