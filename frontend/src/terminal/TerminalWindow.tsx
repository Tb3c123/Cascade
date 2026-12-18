import { FitAddon } from "@xterm/addon-fit";
import { Terminal } from "@xterm/xterm";
import "@xterm/xterm/css/xterm.css";
import { useEffect, useRef, useState } from "react";
import { IconX } from "../shared/icons";
import { type TermMode, wsUrl } from "./api";
import { termVi as t } from "./text";

const cssVar = (name: string, fallback: string) =>
  getComputedStyle(document.documentElement).getPropertyValue(name).trim() || fallback;

/** Cửa sổ xterm nối WebSocket một lần; Esc và Ctrl-C đi vào terminal, chỉ nút Đóng mới đóng. */
export default function TerminalWindow({ ticket, mode, onClose }: { ticket: string; mode: TermMode; onClose: () => void }) {
  const host = useRef<HTMLDivElement>(null);
  const [state, setState] = useState<"connecting" | "open" | string>("connecting");

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const term = new Terminal({
      cursorBlink: true, fontSize: 13, scrollback: 3000, convertEol: false,
      fontFamily: cssVar("--font-mono", "ui-monospace, monospace"),
      theme: { background: cssVar("--bg", "#0b0b0c"), foreground: cssVar("--text", "#e6e6e6"), cursor: cssVar("--text", "#e6e6e6") },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.open(el);
    fit.fit();
    let sock: WebSocket | null = null;
    const enc = new TextEncoder();
    const sendSize = () => sock?.readyState === WebSocket.OPEN && sock.send(JSON.stringify({ cols: term.cols, rows: term.rows }));
    const ro = new ResizeObserver(() => { fit.fit(); sendSize(); });
    const input = term.onData((s) => sock?.readyState === WebSocket.OPEN && sock.send(enc.encode(s)));
    // Hoãn một nhịp: StrictMode chạy effect hai lần, vé chỉ dùng được một lần.
    const timer = window.setTimeout(() => {
      sock = new WebSocket(wsUrl(ticket, term.cols, term.rows));
      sock.binaryType = "arraybuffer";
      sock.onopen = () => { setState("open"); sendSize(); term.focus(); };
      sock.onmessage = (e) => {
        if (typeof e.data !== "string") return term.write(new Uint8Array(e.data as ArrayBuffer));
        try { const m = JSON.parse(e.data) as { t?: string; reason?: string }; if (m.t === "exit") setState(m.reason ?? t.disconnected); } catch { /* bỏ qua */ }
      };
      sock.onclose = () => setState((s) => (s === "open" || s === "connecting" ? t.disconnected : s));
      ro.observe(el);
    }, 0);
    return () => { window.clearTimeout(timer); ro.disconnect(); input.dispose(); sock?.close(); term.dispose(); };
  }, [ticket]);

  const ended = state !== "open" && state !== "connecting";
  return (
    <div className="tm-window" role="dialog" aria-label={t.title(mode)}>
      <div className="tm-head">
        <b>{t.title(mode)}</b>
        <span className="cb-dim">{t.privacy}</span>
        <button type="button" className="btn icon ghost" aria-label={t.close} onClick={onClose}><IconX /></button>
      </div>
      <div className="tm-screen" ref={host} />
      {(ended || state === "connecting") && (
        <div className="tm-foot" role="status">
          <span>{ended ? t.ended(state) : t.connecting}</span>
          {ended && <button type="button" className="ctl upd-main" onClick={onClose}>{t.close}</button>}
        </div>
      )}
    </div>
  );
}
