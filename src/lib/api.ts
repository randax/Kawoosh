import { invoke } from "@tauri-apps/api/core";
import type { WorkspaceInfo, ResponseInfo } from "./types";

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
