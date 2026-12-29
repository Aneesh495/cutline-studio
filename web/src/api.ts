import type { ProjectResponse, ScopesResponse } from "./types";

const BASE = "";

async function requestJson<T>(url: string, init?: RequestInit): Promise<T> {
  const resp = await fetch(`${BASE}${url}`, {
    headers: { "Content-Type": "application/json" },
    ...init,
  });
  const data = await resp.json();
  if (!resp.ok || data.ok === false) {
    throw new Error(data.error || `Request failed (${resp.status})`);
  }
  return data as T;
}

export function fetchProject(): Promise<ProjectResponse> {
  return requestJson<ProjectResponse>("/api/project");
}

export function fetchHealth(): Promise<Record<string, unknown>> {
  return requestJson<Record<string, unknown>>("/api/health");
}

export function fetchScopes(frame: number, proxy: boolean): Promise<ScopesResponse> {
  return requestJson<ScopesResponse>(`/api/render/scopes?frame=${frame}&proxy=${proxy}`);
}

export function frameImageUrl(frame: number, proxy: boolean, bust: number): string {
  return `${BASE}/api/render/frame?frame=${frame}&proxy=${proxy}&v=${bust}`;
}

export function dispatchEdit(action: unknown): Promise<ProjectResponse> {
  return requestJson<ProjectResponse>("/api/edit", {
    method: "POST",
    body: JSON.stringify(action),
  });
}

export function postUndo(): Promise<ProjectResponse> {
  return requestJson<ProjectResponse>("/api/undo", { method: "POST" });
}

export function postRedo(): Promise<ProjectResponse> {
  return requestJson<ProjectResponse>("/api/redo", { method: "POST" });
}

export function postSave(): Promise<{ ok: boolean; saved: string }> {
  return requestJson<{ ok: boolean; saved: string }>("/api/save", { method: "POST" });
}

export function postToggleProxy(useProxy: boolean, mediaId?: string): Promise<ProjectResponse> {
  return requestJson<ProjectResponse>("/api/proxy/toggle", {
    method: "POST",
    body: JSON.stringify({ use_proxy: useProxy, media_id: mediaId ?? null }),
  });
}

export function postRelinkMedia(mediaId: string, newPath: string): Promise<ProjectResponse> {
  return requestJson<ProjectResponse>("/api/media/relink", {
    method: "POST",
    body: JSON.stringify({ media_id: mediaId, new_path: newPath, require_exact_sha256: false }),
  });
}

export function postApplyPreset(presetIndex: number, mediaId?: string): Promise<ProjectResponse> {
  return requestJson<ProjectResponse>("/api/preset/apply", {
    method: "POST",
    body: JSON.stringify({ preset_index: presetIndex, media_id: mediaId ?? null }),
  });
}

export function fetchOtioExport(): Promise<{ ok: boolean; otio: unknown; report: unknown }> {
  return requestJson<{ ok: boolean; otio: unknown; report: unknown }>("/api/otio/export");
}

export function postExportJob(preset: string, proxyMode: boolean): Promise<{ ok: boolean; result: unknown }> {
  return requestJson<{ ok: boolean; result: unknown }>("/api/export", {
    method: "POST",
    body: JSON.stringify({ preset, proxy_mode: proxyMode }),
  });
}

export function fetchNotices(): Promise<{ ok: boolean; notices_markdown: string; codec_status: unknown }> {
  return requestJson<{ ok: boolean; notices_markdown: string; codec_status: unknown }>("/api/notices");
}
