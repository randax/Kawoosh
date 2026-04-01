import { invoke } from "@tauri-apps/api/core";
import type { WorkspaceInfo, ResponseInfo, AdHocHeader } from "./types";

export async function loadWorkspace(path: string): Promise<WorkspaceInfo> {
  return await invoke<WorkspaceInfo>("load_workspace", { path });
}

export async function sendRequest(
  collectionIndex: number,
  requestIndex: number,
  env?: string
): Promise<ResponseInfo> {
  return await invoke<ResponseInfo>("send_request", {
    collectionIndex,
    requestIndex,
    env: env ?? null,
  });
}

export async function sendAdhocRequest(
  method: string,
  url: string,
  headers: AdHocHeader[],
  body?: string,
  bodyType?: string
): Promise<ResponseInfo> {
  return await invoke<ResponseInfo>("send_adhoc_request", {
    method,
    url,
    headers,
    body: body ?? null,
    bodyType: bodyType ?? null,
  });
}
