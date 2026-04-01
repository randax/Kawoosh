<script lang="ts">
  import type { AdHocHeader } from "./types";

  interface Props {
    method: string;
    url: string;
    headers: AdHocHeader[];
    body: string;
    bodyType: string;
    onmethodchange: (method: string) => void;
    onurlchange: (url: string) => void;
    onheaderschange: (headers: AdHocHeader[]) => void;
    onbodychange: (body: string) => void;
    onbodytypechange: (bodyType: string) => void;
  }

  let {
    method,
    url,
    headers,
    body,
    bodyType,
    onmethodchange,
    onurlchange,
    onheaderschange,
    onbodychange,
    onbodytypechange,
  }: Props = $props();

  const methods = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

  function addHeader() {
    onheaderschange([...headers, { name: "", value: "" }]);
  }

  function removeHeader(index: number) {
    onheaderschange(headers.filter((_, i) => i !== index));
  }

  function updateHeader(index: number, field: "name" | "value", val: string) {
    const updated = headers.map((h, i) =>
      i === index ? { ...h, [field]: val } : h
    );
    onheaderschange(updated);
  }
</script>

<div class="composer">
  <div class="url-bar">
    <select value={method} onchange={(e) => onmethodchange(e.currentTarget.value)}>
      {#each methods as m}
        <option value={m}>{m}</option>
      {/each}
    </select>
    <input
      class="url-input"
      type="text"
      value={url}
      placeholder="https://api.example.com/endpoint"
      oninput={(e) => onurlchange(e.currentTarget.value)}
    />
  </div>

  <details class="section" open>
    <summary>
      Headers
      <button class="add-btn" onclick={addHeader}>+</button>
    </summary>
    <div class="headers-editor">
      {#each headers as header, i}
        <div class="header-row">
          <input
            type="text"
            placeholder="Header name"
            value={header.name}
            oninput={(e) => updateHeader(i, "name", e.currentTarget.value)}
          />
          <input
            type="text"
            placeholder="Value"
            value={header.value}
            oninput={(e) => updateHeader(i, "value", e.currentTarget.value)}
          />
          <button class="remove-btn" onclick={() => removeHeader(i)}>x</button>
        </div>
      {/each}
    </div>
  </details>

  {#if method !== "GET" && method !== "HEAD" && method !== "OPTIONS"}
    <details class="section" open>
      <summary>Body</summary>
      <div class="body-editor">
        <select
          class="body-type-select"
          value={bodyType}
          onchange={(e) => onbodytypechange(e.currentTarget.value)}
        >
          <option value="json">JSON</option>
          <option value="text">Text</option>
          <option value="form">Form URL-Encoded</option>
        </select>
        <textarea
          class="body-textarea"
          placeholder={bodyType === "json" ? '{\n  "key": "value"\n}' : "Request body..."}
          value={body}
          oninput={(e) => onbodychange(e.currentTarget.value)}
          rows="8"
        ></textarea>
      </div>
    </details>
  {/if}
</div>

<style>
  .composer { padding: 16px; }
  .url-bar {
    display: flex;
    gap: 8px;
    margin-bottom: 16px;
  }
  .url-bar select {
    background: #222;
    color: #4caf50;
    border: 1px solid #333;
    padding: 8px 12px;
    border-radius: 4px;
    font-size: 14px;
    font-weight: 700;
    cursor: pointer;
  }
  .url-input {
    flex: 1;
    background: #1a1a1a;
    color: #ccc;
    border: 1px solid #333;
    padding: 8px 12px;
    border-radius: 4px;
    font-size: 14px;
    font-family: monospace;
  }
  .url-input:focus { border-color: #6ec6ff; outline: none; }
  .section { margin-bottom: 12px; }
  .section summary {
    font-weight: 600;
    color: #aaa;
    cursor: pointer;
    padding: 4px 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .add-btn {
    background: #333;
    color: #aaa;
    border: none;
    width: 22px;
    height: 22px;
    border-radius: 3px;
    cursor: pointer;
    font-size: 14px;
    line-height: 1;
  }
  .add-btn:hover { background: #444; color: #fff; }
  .headers-editor { padding: 8px 0; }
  .header-row {
    display: flex;
    gap: 6px;
    margin-bottom: 4px;
  }
  .header-row input {
    flex: 1;
    background: #1a1a1a;
    color: #ccc;
    border: 1px solid #333;
    padding: 6px 8px;
    border-radius: 4px;
    font-size: 12px;
    font-family: monospace;
  }
  .header-row input:focus { border-color: #6ec6ff; outline: none; }
  .remove-btn {
    background: transparent;
    color: #666;
    border: none;
    cursor: pointer;
    padding: 0 6px;
    font-size: 14px;
  }
  .remove-btn:hover { color: #f44336; }
  .body-editor { padding: 8px 0; }
  .body-type-select {
    background: #222;
    color: #ccc;
    border: 1px solid #333;
    padding: 4px 8px;
    border-radius: 4px;
    font-size: 12px;
    margin-bottom: 8px;
  }
  .body-textarea {
    width: 100%;
    background: #1a1a1a;
    color: #ccc;
    border: 1px solid #333;
    padding: 8px;
    border-radius: 4px;
    font-size: 12px;
    font-family: monospace;
    resize: vertical;
    box-sizing: border-box;
  }
  .body-textarea:focus { border-color: #6ec6ff; outline: none; }
</style>
