import { apiFetch, jsonBody } from "../client";

export interface StitchConfigResp {
  configured: boolean;
  masked: string;
}
export interface StitchLink {
  stitch_project_id: string;
  stitch_url: string;
  source?: string;
}
export interface LocalDesignScreen {
  id: string;
  title: string;
  kind: "html" | "image";
  path: string;
  html?: string;
}
export interface StitchScreensResp {
  configured: boolean;
  link?: StitchLink | null;
  design_md?: string | null;
  local_screens: LocalDesignScreen[];
  remote_screens: unknown;
  remote_error?: string | null;
}
export interface ArtifactItem {
  name: string;
  path: string;
  kind: string;
  modified_at?: number | null;
  status?: "writing" | "done" | null;
}
export interface OverviewResp {
  workspace_dir: string;
  git_changes: Array<{ status: string; path: string }>;
  git_stats?: { added: number; deleted: number };
  git_diff: string;
  artifacts: ArtifactItem[];
  files: Array<{ name: string; path: string; is_dir: boolean }>;
  stitch_link?: StitchLink | null;
}

export function getStitchConfig() {
  return apiFetch<StitchConfigResp>("/api/stitch/config");
}

export function saveStitchConfig(api_key: string) {
  return apiFetch<{ ok: boolean; configured: boolean }>("/api/stitch/config", {
    method: "PUT",
    body: jsonBody({ api_key }),
  });
}

export function listStitchProjects() {
  return apiFetch<{ configured: boolean; projects: unknown }>("/api/stitch/projects");
}

export function linkStitchProject(workspace_id: string, stitch_project_id: string, stitch_url = "") {
  return apiFetch<{ ok: boolean; link: StitchLink }>("/api/stitch/link", {
    method: "PUT",
    body: jsonBody({ workspace_id, stitch_project_id, stitch_url }),
  });
}

export function getStitchScreens(workspaceId?: string | null) {
  const q = workspaceId ? `?workspace_id=${encodeURIComponent(workspaceId)}` : "";
  return apiFetch<StitchScreensResp>(`/api/stitch/screens${q}`);
}

/** Ảnh Stitch cần máy chủ tải hộ vì trình duyệt không có khóa API. */
export function stitchAssetUrl(url?: string) {
  return url && /^https:\/\//.test(url) ? `/api/stitch/asset?url=${encodeURIComponent(url)}` : url;
}

/** Ảnh của một tệp Stitch (`projects/<id>/files/<id>`); máy chủ tải qua MCP vì URL gốc đòi đăng nhập. */
export function stitchFileUrl(name: string) {
  return `/api/stitch/file?name=${encodeURIComponent(name)}`;
}

/** Chấp nhận `123`, `projects/123` hoặc đường dẫn dự án; trả về đúng ID số. */
export function stitchProjectId(raw: string) {
  const tail = raw.trim().split("projects/").pop() ?? "";
  return tail.split(/[/?#\s]/)[0] ?? "";
}

export function getProjectOverview(workspaceId?: string | null) {
  const q = workspaceId ? `?workspace_id=${encodeURIComponent(workspaceId)}` : "";
  return apiFetch<OverviewResp>(`/api/overview${q}`);
}

export function getGitBranch(workspaceId: string) {
  return apiFetch<{ branch: string | null }>(`/api/git/branch?workspace_id=${encodeURIComponent(workspaceId)}`);
}
