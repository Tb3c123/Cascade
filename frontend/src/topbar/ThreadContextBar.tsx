import { Suspense, lazy, useCallback, useEffect, useRef, useState } from "react";
import type { AgentRoleInfo, CliName, CliSessionRow, WorkspaceInfo } from "../api";
import { cliLabel, formatTokens } from "../shared/format";
import { IconLink } from "../shared/icons";
import { vi } from "../shared/vi";
import { AttachSessionModal } from "./AttachSessionModal";
import { WorktreeChip } from "./WorktreeChip";
const KanboardDrawer = lazy(() => import("./KanboardDrawer").then((m) => ({ default: m.KanboardDrawer })));

export interface ThreadContextBarProps {
  threadId: string | null;
  workspaceId?: string | null;
  workspaces?: WorkspaceInfo[];
  roles: AgentRoleInfo[];
  selectedRole: string;
  branch?: string | null;
  nativeSessions: CliSessionRow[];
  activeCli?: CliName;
  turnCount?: number;
  rolloverTurns?: number;
  rolloverTokens?: number;
  wrapUpBusy?: boolean;
  wrapUpRunning?: boolean;
  kanboardProjectId?: number | null;
  onInjectTask?: (text: string) => void;
  onWrapUp?: () => void;
  onChangeRole: (roleId: string) => void;
  onAttachSession?: (cli: CliName, nativeId: string) => Promise<void>;
}

const ITEM = { width: "100%", justifyContent: "flex-start", gap: 8 } as const;
// biome-ignore format: Keep this component within the agreed file line cap.
export function ThreadContextBar(p: ThreadContextBarProps) {
  const [attachOpen, setAttachOpen] = useState(false);
  const [kanboardOpen, setKanboardOpen] = useState(false);
  const [moreOpen, setMoreOpen] = useState(false);
  const wrapRef = useRef<HTMLDivElement>(null);
  const closeKanboard = useCallback(() => setKanboardOpen(false), []);
  useEffect(() => {
    if (!moreOpen) return;
    const away = (e: MouseEvent) => { if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) setMoreOpen(false); };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setMoreOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [moreOpen]);
  const chip = { display: "inline-flex", alignItems: "center", gap: 4, flex: "none" } as const;
  const near = p.turnCount !== undefined && !!p.rolloverTurns && p.turnCount / p.rolloverTurns >= 0.75;
  const tokens = p.nativeSessions.find((s) => s.cli === p.activeCli)?.ctx_tokens;

  return (
    <div className="context-bar-wrap" ref={wrapRef}>
      <div className="context-strip">
        <label className="ctl">{vi.context.role}
          <select value={p.selectedRole} onChange={(e) => p.onChangeRole(e.target.value)}>
            {p.roles.map((r) => <option key={r.id} value={r.id} title={r.responsibility}>{r.display_name}</option>)}
          </select>
        </label>
        {p.nativeSessions.map((s) => {
          const on = s.cli === p.activeCli;
          const tip = on ? vi.context.activeTip(cliLabel(s.cli)) : vi.context.idleTip(cliLabel(s.cli), p.activeCli ? cliLabel(p.activeCli) : "");
          return (
            <span key={`${s.cli}:${s.native_id}`} className={`att c-${s.cli}${on ? " active" : " idle"}`} style={chip} title={tip} aria-current={on ? "true" : undefined}>
              <span className="dot" aria-hidden="true" />
              <span>{cliLabel(s.cli)} · {vi.context.runs(s.turn_count)}</span>
              {on && <span className="att-state">{vi.context.activeBadge}</span>}
            </span>
          );
        })}
        {p.threadId && p.branch && <WorktreeChip key={p.threadId} threadId={p.threadId} branch={p.branch} />}
        {p.threadId !== null && tokens && p.rolloverTokens ? (
          <span className={`ctx-pill${near || tokens / p.rolloverTokens >= 0.75 ? " warn" : ""}`} title={vi.context.ctxTokensTip}>
            {vi.context.ctxTokens(formatTokens(tokens), formatTokens(p.rolloverTokens))}
          </span>
        ) : p.threadId !== null && p.rolloverTurns ? (
          <span className={`ctx-pill${near ? " warn" : ""}`} title={vi.contextShared}>{vi.context.ctxTurns(p.turnCount ?? 0, p.rolloverTurns)}</span>
        ) : null}
        <button type="button" className="ctl ctx-more-btn" aria-haspopup="menu" aria-expanded={moreOpen} aria-label="Thao tác ngữ cảnh" onClick={() => setMoreOpen((o) => !o)}>
          {p.wrapUpRunning && <span className="spin" aria-hidden="true" />}⋯
        </button>
      </div>
      {moreOpen && (
        <div className="popover ctx-more-pop" role="menu">
          <button type="button" role="menuitem" className="btn ghost" style={ITEM} disabled={!p.onAttachSession} title={vi.context.attachHint} onClick={() => { setMoreOpen(false); setAttachOpen(true); }}>
            <IconLink />{vi.context.attachExisting}
          </button>
          <button type="button" role="menuitem" className="btn ghost" style={ITEM} onClick={() => { setMoreOpen(false); setKanboardOpen(true); }}>
            Kanboard
          </button>
          {p.threadId !== null && p.onWrapUp && (
            <button type="button" role="menuitem" className="btn ghost" style={ITEM} disabled={p.wrapUpBusy} aria-busy={p.wrapUpRunning} onClick={() => { setMoreOpen(false); p.onWrapUp?.(); }}>
              {p.wrapUpRunning ? vi.wrapUpRunning : vi.wrapUpBtn}
            </button>
          )}
        </div>
      )}
      <Suspense fallback={null}>{kanboardOpen && <KanboardDrawer key={p.kanboardProjectId ?? 0} projectId={p.kanboardProjectId ?? 0} workspaces={p.workspaces} onClose={closeKanboard} onInjectTask={p.onInjectTask} />}</Suspense>
      {attachOpen && p.onAttachSession && <AttachSessionModal workspaceId={p.workspaceId} onClose={() => setAttachOpen(false)} onAttachSession={p.onAttachSession} />}
    </div>
  );
}
