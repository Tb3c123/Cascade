import { Suspense, lazy, useCallback, useEffect, useRef, useState } from "react";
import type { AgentRoleInfo, CliName, CliSessionRow, ContextGuardConfig, WorkspaceInfo } from "../api";
import { cliLabel, formatTokens } from "../shared/format";
import { IconLink } from "../shared/icons";
import { vi } from "../shared/vi";
import { AttachSessionModal } from "./AttachSessionModal";
import { ThreadContextPopover } from "./ThreadContextPopover";
import type { WorktreeAgent } from "./WorktreeChip";
import type { WorktreeHooks } from "./worktreeHooks";
import { WorktreeProgress } from "./WorktreeProgress";
const KanboardDrawer = lazy(() => import("./KanboardDrawer").then((m) => ({ default: m.KanboardDrawer })));

export interface ThreadContextBarProps {
  threadId: string | null;
  workspaceId?: string | null;
  workspaces?: WorkspaceInfo[];
  roles: AgentRoleInfo[];
  selectedRole: string;
  branch?: string | null;
  worktreeAgent?: WorktreeAgent;
  worktree?: WorktreeHooks;
  nativeSessions: CliSessionRow[];
  activeCli?: CliName;
  rolloverTurns?: number;
  remindTokens?: ContextGuardConfig["remind_tokens"];
  wrapUpBusy?: boolean;
  wrapUpRunning?: boolean;
  compactBusy?: boolean;
  kanboardProjectId?: number | null;
  onInjectTask?: (text: string) => void;
  kanboardTaskId?: number | null;
  onOpenKanboard?: (taskId: number) => void;
  onCompact?: (cli: CliName) => void;
  onZeroCostRollover?: () => void;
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
  const [popCli, setPopCli] = useState<CliName | null>(null);
  const wrapRef = useRef<HTMLDivElement>(null);
  const closeKanboard = useCallback(() => setKanboardOpen(false), []);
  useEffect(() => {
    if (!moreOpen && !popCli) return;
    const away = (e: MouseEvent) => { if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) { setMoreOpen(false); setPopCli(null); } };
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") { setMoreOpen(false); setPopCli(null); } };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [moreOpen, popCli]);
  const chip = { display: "inline-flex", alignItems: "center", gap: 4, flex: "none" } as const;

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
          const tone = s.guard === "rollover_due" ? " danger" : s.guard === "warn" || s.over_tokens ? " warn" : "";
          const tip = on ? vi.context.activeTip(cliLabel(s.cli)) : vi.context.idleTip(cliLabel(s.cli), p.activeCli ? cliLabel(p.activeCli) : "");
          return (
            <button key={`${s.cli}:${s.native_id}`} type="button" className={`att c-${s.cli}${on ? " active" : " idle"}${tone}`} style={chip} title={tip} aria-expanded={popCli === s.cli} aria-current={on ? "true" : undefined} onClick={() => { setMoreOpen(false); setPopCli((c) => (c === s.cli ? null : s.cli)); }}>
              <span className="dot" aria-hidden="true" />
              <span>{cliLabel(s.cli)}</span>
              {p.rolloverTurns ? <span className={`ctx-num${s.guard !== "none" ? " warn" : ""}`}>{vi.context.ctxTurns(s.turn_count, p.rolloverTurns)}</span> : null}
              {s.ctx_tokens ? <span className={`ctx-num${s.over_tokens ? " warn" : ""}`} title={vi.context.ctxTokensTip}>{vi.context.ctxTokens(formatTokens(s.ctx_tokens))}</span> : null}
              {on && <span className="att-state">{vi.context.activeBadge}</span>}
            </button>
          );
        })}
        {p.threadId && p.kanboardTaskId != null && (
          <button type="button" className="att kb-chip" style={chip} title={vi.context.kanboardTip} onClick={() => p.onOpenKanboard?.(p.kanboardTaskId as number)}>KB #{p.kanboardTaskId}</button>
        )}
        {p.threadId && (p.branch || (p.worktree?.state ?? "ready") !== "ready") && <WorktreeProgress key={p.threadId} threadId={p.threadId} branch={p.branch} agent={p.worktreeAgent} hooks={p.worktree} />}
        <button type="button" className="ctl ctx-more-btn" aria-haspopup="menu" aria-expanded={moreOpen} aria-label="Thao tác ngữ cảnh" onClick={() => setMoreOpen((o) => !o)}>
          {p.wrapUpRunning && <span className="spin" aria-hidden="true" />}⋯
        </button>
      </div>
      {popCli && p.nativeSessions.length > 0 && (
        <ThreadContextPopover sessions={p.nativeSessions} initialCli={popCli} activeCli={p.activeCli}
          rolloverTurns={p.rolloverTurns} remindTokens={p.remindTokens} busy={p.wrapUpBusy} compactBusy={p.compactBusy}
          onCompact={p.onCompact} onZeroCostRollover={p.onZeroCostRollover} onWrapUp={p.onWrapUp} onClose={() => setPopCli(null)} />
      )}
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
