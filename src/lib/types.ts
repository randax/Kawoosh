export interface WorkspaceInfo {
  name: string;
  environments: string[];
  collections: CollectionInfo[];
}

export interface CollectionInfo {
  name: string;
  requests: RequestInfo[];
}

export interface RequestInfo {
  name: string;
  request_type: string;
  method: string | null;
  url: string;
}

export interface ResponseInfo {
  status: number;
  status_text: string;
  headers: Record<string, string>;
  body: string;
  duration_ms: number;
  body_size: number;
}

export interface AdHocHeader {
  name: string;
  value: string;
}
