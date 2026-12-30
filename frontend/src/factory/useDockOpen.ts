import { type RefObject, useEffect, useState } from "react";
import { isFinished } from "./model";
import { emit } from "./store";
import type { FactorySnapshot } from "./types";

const openKey = (sid: string) => `cascade_factory_open:${sid}`;
const hideKey = (sid: string) => `cascade_factory_hidden:${sid}`;
const read = (key: string) => { try { return localStorage.getItem(key); } catch { return null; } };
export const isDockHidden = (sid: string) => read(hideKey(sid)) === "1";
const write = (key: string, on: boolean) => { try { localStorage.setItem(key, on ? "1" : "0"); } catch { /* Lưu trữ là tùy chọn. */ } };

/** Người đọc đang ở đáy chat thì bung Dock không đẩy mất chỗ đang đọc. */
function atChatBottom(dock: HTMLElement | null) {
  const chat = dock?.parentElement?.querySelector(".chat");
  return !chat || chat.scrollHeight - chat.scrollTop - chat.clientHeight < 80;
}

export function useDockOpen(factory: FactorySnapshot, dock: RefObject<HTMLElement>) {
  const sid = factory.session_id;
  const finished = isFinished(factory);
  const [chosen, setChosen] = useState<{ sid: string; open: boolean } | null>(null);
  const [history, setHistory] = useState<string | null>(null);
  const [hiddenSid, setHidden] = useState<string | null>(null);
  const [typing, setTyping] = useState(false);
  // Chỉ quyết định tự bung một lần cho mỗi phiên, rồi nhớ lại.
  useEffect(() => {
    if (factory.status !== "active") return;
    const saved = read(openKey(sid));
    const open = saved === null ? atChatBottom(dock.current) : saved === "1";
    if (saved === null) write(openKey(sid), open);
    setChosen({ sid, open });
  }, [sid, factory.status, dock]);
  // Mobile: bàn phím mở thì nhường chỗ cho ô nhập.
  useEffect(() => {
    const onFocus = (e: FocusEvent) => {
      const composer = e.target instanceof HTMLTextAreaElement && e.target.closest(".composer");
      if (composer && window.matchMedia("(max-width: 768px)").matches) setTyping(true);
    };
    const onBlur = () => setTyping(false);
    document.addEventListener("focusin", onFocus);
    document.addEventListener("focusout", onBlur);
    return () => { document.removeEventListener("focusin", onFocus); document.removeEventListener("focusout", onBlur); };
  }, []);
  const stored = chosen?.sid === sid ? chosen.open : read(openKey(sid)) === "1";
  const open = !typing && (finished ? history === sid : stored);
  return {
    open,
    hidden: finished && (hiddenSid === sid || isDockHidden(sid)),
    toggle: () => {
      setTyping(false);
      if (finished) { setHistory(open ? null : sid); return; }
      write(openKey(sid), !open);
      setChosen({ sid, open: !open });
    },
    hide: () => { write(hideKey(sid), true); setHidden(sid); emit(); },
  };
}
