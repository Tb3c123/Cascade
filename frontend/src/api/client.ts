// Fetch client dùng chung: CSRF header, lỗi có kiểu, callback 401.
const CSRF_KEY = "cascade_csrf";
let csrf: string | null = null;
let onUnauthorized: (() => void) | null = null;

export class ApiError extends Error {
  readonly status: number;
  readonly code: string;
  readonly retryAfter: number | null;
  /** Thân JSON của lỗi, cho API trả thêm trường ngoài `code`/`message`. */
  body?: unknown;
  constructor(status: number, code: string, message: string, retryAfter: number | null = null) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
    this.retryAfter = retryAfter;
  }
}

export function setCsrfToken(token: string | null): void {
  csrf = token;
  try {
    if (token) sessionStorage.setItem(CSRF_KEY, token);
    else sessionStorage.removeItem(CSRF_KEY);
  } catch {
    // sessionStorage có thể bị chặn (chế độ riêng tư) — chỉ giữ trong bộ nhớ.
  }
}

export function getCsrfToken(): string | null {
  if (csrf) return csrf;
  try {
    csrf = sessionStorage.getItem(CSRF_KEY);
  } catch {
    csrf = null;
  }
  return csrf;
}

export function setOnUnauthorized(cb: (() => void) | null): void {
  onUnauthorized = cb;
}

const SAFE_METHODS = new Set(["GET", "HEAD", "OPTIONS"]);

interface ErrorBody {
  code?: string;
  error?: string | { code?: string; message?: string };
  message?: string;
}

function toApiError(res: Response, body: ErrorBody | null): ApiError {
  const nested = body && typeof body.error === "object" ? body.error : null;
  const code = nested?.code ?? body?.code ?? (typeof body?.error === "string" ? body.error : "");
  const message = nested?.message ?? body?.message ?? res.statusText ?? "";
  const ra = Number(res.headers.get("Retry-After"));
  const err = new ApiError(res.status, code || `http_${res.status}`, message, Number.isFinite(ra) && ra > 0 ? ra : null);
  err.body = body;
  return err;
}

export async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const method = (init.method ?? "GET").toUpperCase();
  const headers = new Headers(init.headers);
  const isForm = typeof FormData !== "undefined" && init.body instanceof FormData;
  if (init.body !== undefined && !isForm && !headers.has("Content-Type")) {
    headers.set("Content-Type", "application/json");
  }
  const token = getCsrfToken();
  if (!SAFE_METHODS.has(method) && token) headers.set("X-CSRF-Token", token);
  let res: Response;
  try {
    res = await fetch(path, { ...init, method, headers, credentials: "same-origin" });
  } catch {
    throw new ApiError(0, "network", "network_error");
  }
  const text = res.status === 204 ? "" : await res.text();
  let parsed: unknown = null;
  if (text) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = null;
    }
  }
  if (!res.ok) {
    if (res.status === 401) onUnauthorized?.();
    throw toApiError(res, parsed as ErrorBody | null);
  }
  return parsed as T;
}

export function jsonBody(value: unknown): RequestInit["body"] {
  return JSON.stringify(value);
}
