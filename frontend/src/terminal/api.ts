import { apiFetch } from "../api/client";

export type TermMode = "login" | "shell";

export interface TermAudit {
  at: number;
  event: "open" | "close" | "settings";
  mode: string;
  ip: string;
  reason: string;
}

export interface TermView {
  enabled: boolean;
  full_shell: boolean;
  /** Máy chủ đặt `CASCADE_TERMINAL=off`. */
  locked: boolean;
  active: { mode: TermMode; started_at: number } | null;
  idle_secs: number;
  max_secs: number;
  audit: TermAudit[];
  ticket?: string;
}

interface SaveBody { enabled: boolean; full_shell?: boolean; totp?: string; open?: TermMode }

const post = <T>(path: string, body: unknown) => apiFetch<T>(path, { method: "POST", body: JSON.stringify(body) });

export const getTerminal = () => apiFetch<TermView>("/api/terminal");
export const saveTerminal = (body: SaveBody) => post<TermView>("/api/terminal/settings", body);
export const getTicket = (totp: string, mode: TermMode) => post<{ ticket: string }>("/api/terminal/ticket", { totp, mode });
export const closeTerminal = () => post<{ closed: boolean }>("/api/terminal/close", {});

export function wsUrl(ticket: string, cols: number, rows: number) {
  const proto = window.location.protocol === "https:" ? "wss" : "ws";
  return `${proto}://${window.location.host}/api/terminal/ws?ticket=${encodeURIComponent(ticket)}&cols=${cols}&rows=${rows}`;
}

/** Mở bằng một mã TOTP: terminal đang tắt thì bật kèm mở luôn (mỗi mã chỉ dùng một lần). */
export async function openWithTotp(view: TermView, totp: string, mode: TermMode): Promise<string> {
  if (view.enabled) return (await getTicket(totp, mode)).ticket;
  const next = await saveTerminal({ enabled: true, totp, open: mode });
  if (!next.ticket) throw new Error("Đã bật terminal nhưng chưa mở được, thử lại với mã mới.");
  return next.ticket;
}
