// Google chuyển về `/?auth=...` hoặc `/?auth_error=...`.
import { authText } from "./text";

export interface OAuthNotice { ok: boolean; text: string }

export function readOAuthResult(search: string): OAuthNotice | null {
  const q = new URLSearchParams(search);
  const error = q.get("auth_error");
  if (error) return { ok: false, text: authText.googleError[error] ?? authText.googleError.google_failed };
  return q.get("auth") === "google_linked" ? { ok: true, text: authText.googleLinked } : null;
}

export function clearOAuthResult(): void {
  const url = new URL(window.location.href);
  if (!url.searchParams.has("auth") && !url.searchParams.has("auth_error")) return;
  url.searchParams.delete("auth");
  url.searchParams.delete("auth_error");
  window.history.replaceState(null, "", url);
}
