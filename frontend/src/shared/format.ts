import type { CliName } from "../api/types";
import { vi } from "./vi";

export type QuotaLevel = "ok" | "warn" | "danger";

const nowSec = () => Math.floor(Date.now() / 1000);

// Mốc ngắn cho sidebar: now · 1m · 2h · 2d (tabular-nums ở CSS).
export function relTime(unixSec: number): string {
  const d = Math.max(0, nowSec() - unixSec);
  if (d < 60) return vi.sidebar.now;
  if (d < 3600) return `${Math.floor(d / 60)}m`;
  if (d < 86400) return `${Math.floor(d / 3600)}h`;
  return `${Math.floor(d / 86400)}d`;
}

export function formatTime(unixSec: number): string {
  const d = new Date(unixSec * 1000);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${p(d.getHours())}:${p(d.getMinutes())}`;
}

// 332.074 → "332 nghìn"; 1.201.094 → "1,2 triệu".
export function formatTokens(n: number): string {
  if (n < 1000) return String(n);
  if (n < 999_500) return `${Math.round(n / 1000)} nghìn`;
  return `${(n / 1_000_000).toLocaleString("vi-VN", { maximumFractionDigits: 1 })} triệu`;
}

export function formatUsd(v: number | null | undefined): string {
  if (v === null || v === undefined || Number.isNaN(v)) return "—";
  return `$${v.toLocaleString("vi-VN", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

// <70% ok · 70–89% warn · ≥90% hoặc đang Cooldown = danger (DESIGN.md §2.5).
export function quotaLevel(pct: number | null | undefined, cooldownUntil?: number | null): QuotaLevel {
  if (cooldownUntil && cooldownUntil > nowSec()) return "danger";
  if (pct === null || pct === undefined) return "ok";
  if (pct >= 90) return "danger";
  return pct >= 70 ? "warn" : "ok";
}

export function extractTotpSecret(otpauthUri: string): string {
  const m = /[?&]secret=([^&#]+)/i.exec(otpauthUri);
  if (!m) return "";
  try {
    return decodeURIComponent(m[1]).replace(/\s+/g, "");
  } catch {
    return m[1];
  }
}

export function cliLabel(cli: CliName): string {
  return cli;
}

export function cliLetter(cli: CliName): string {
  return cli === "codex" ? "X" : cli.charAt(0).toUpperCase();
}
