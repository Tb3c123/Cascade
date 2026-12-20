import { useCallback, useState } from "react";
import type { AgentRoleInfo, CliName, CliSessionRow, WorkspaceInfo } from "../api";
import { cliLabel } from "../shared/format";
import { IconLink } from "../shared/icons";
import { vi } from "../shared/vi";
import { AttachSessionModal } from "./AttachSessionModal";
import { WorktreeChip } from "./WorktreeChip";
import { KanboardDrawer } from "./KanboardDrawer";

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
  wrapUpBusy?: boolean;
  wrapUpRunning?: boolean;
  kanboardProjectId?: number | null;
  onInjectTask?: (text: string) => void;
  onWrapUp?: () => void;
  onChangeRole: (roleId: string) => void;
  onAttachSession?: (cli: CliName, nativeId: string) => Promise<void>;
}

// biome-ignore format: Keep this component within the agreed file line cap.
export function ThreadContextBar(p: ThreadContextBarProps) {
  const [attachOpen, setAttachOpen] = useState(false);
  const [kanboardOpen, setKanboardOpen] = useState(false);
  const closeKanboard = useCallback(() => setKanboardOpen(false), []);
  const chip = { display: "inline-flex", alignItems: "center", gap: 4, flex: "none" } as const;
  const near = p.turnCount !== undefined && !!p.rolloverTurns && p.turnCount / p.rolloverTurns >= 0.75;

  return (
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
      <button type="button" className="ctl" disabled={!p.onAttachSession} title={vi.context.attachHint} onClick={() => setAttachOpen(true)}>
        <IconLink />{vi.context.attachExisting}
      </button>
      <button type="button" className="ctl" aria-haspopup="dialog" onClick={() => setKanboardOpen(true)}>Kanboard</button>
      {p.threadId && p.branch && <WorktreeChip key={p.threadId} threadId={p.threadId} branch={p.branch} />}
      {p.threadId !== null && p.rolloverTurns ? (
        <span className={`ctx-pill${near ? " warn" : ""}`} title={vi.contextShared}>
          {vi.context.ctxTurns(p.turnCount ?? 0, p.rolloverTurns)}
        </span>
      ) : null}
      {p.threadId !== null && p.onWrapUp && (
        <button type="button" className="wrapup-btn" disabled={p.wrapUpBusy} aria-busy={p.wrapUpRunning} onClick={p.onWrapUp}>
          {p.wrapUpRunning && <span className="spin" aria-hidden="true" />}
          <span aria-live="polite">{p.wrapUpRunning ? vi.wrapUpRunning : vi.wrapUpBtn}</span>
        </button>
      )}
      {kanboardOpen && <KanboardDrawer key={p.kanboardProjectId ?? 0} projectId={p.kanboardProjectId ?? 0}
        workspaces={p.workspaces} onClose={closeKanboard} onInjectTask={p.onInjectTask} />}
      {attachOpen && p.onAttachSession && <AttachSessionModal workspaceId={p.workspaceId}
        onClose={() => setAttachOpen(false)} onAttachSession={p.onAttachSession} />}
    </div>
  );
}
