import { ApiError } from "../api";
import { vi } from "../shared/vi";
import { authText } from "./text";

export function errorText(e: unknown): string {
  if (e instanceof ApiError) {
    if (e.status === 0) return vi.errors.network;
    if (e.status === 429) return vi.auth.tooMany(e.retryAfter ?? 30);
    if (e.message) return e.message;
  }
  // Lỗi WebAuthn của trình duyệt có thông báo tiếng Anh, đổi sang tiếng Việt.
  if (e instanceof DOMException) return authText.webauthn[e.name] ?? authText.webauthnOther;
  return vi.errors.generic;
}
