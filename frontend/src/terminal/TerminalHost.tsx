import { lazy, Suspense } from "react";
import { closeTerminalWindow, useTerminalWindow } from "./store";
import "./terminal.css";

const TerminalWindow = lazy(() => import("./TerminalWindow"));

/** Gắn một lần ở topbar; xterm chỉ tải khi mở terminal lần đầu. */
export function TerminalHost({ onClosed }: { onClosed: () => void }) {
  const cur = useTerminalWindow();
  if (!cur) return null;
  const close = () => { closeTerminalWindow(); onClosed(); };
  return (
    <Suspense fallback={null}>
      <TerminalWindow key={cur.ticket} ticket={cur.ticket} mode={cur.mode} onClose={close} />
    </Suspense>
  );
}
