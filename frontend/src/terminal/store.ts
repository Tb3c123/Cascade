import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { getTerminal, type TermMode, type TermView } from "./api";

export interface OpenTerminal { ticket: string; mode: TermMode }

let current: OpenTerminal | null = null;
const subs = new Set<() => void>();
const emit = () => { for (const f of subs) f(); };
const subscribe = (f: () => void) => { subs.add(f); return () => { subs.delete(f); }; };

/** Cửa sổ terminal sống ngoài hộp Quản lý CLI, nên đóng hộp không cắt phiên. */
export function openTerminal(o: OpenTerminal) { current = o; emit(); }
export function closeTerminalWindow() { current = null; emit(); }
export const useTerminalWindow = () => useSyncExternalStore(subscribe, () => current);

/** Cài đặt terminal web; đọc lại khi cửa sổ mở hoặc đóng. */
export function useTerminal() {
  const [view, setView] = useState<TermView | null>(null);
  const reload = useCallback(async () => { try { setView(await getTerminal()); } catch { /* giữ trạng thái cũ */ } }, []);
  useEffect(() => {
    void reload();
    return subscribe(() => window.setTimeout(() => void reload(), 300));
  }, [reload]);
  return { view, setView, reload };
}

export type TermState = ReturnType<typeof useTerminal>;
