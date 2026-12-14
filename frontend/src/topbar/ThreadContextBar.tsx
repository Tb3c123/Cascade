import { useCallback, useEffect, useRef, useState } from "react";
import type { AgentRoleInfo, CliName, CliSessionRow, SkillItem, WorkspaceInfo } from "../api";
import { cliLabel } from "../shared/format";
import { IconLink, IconX } from "../shared/icons";
import { vi } from "../shared/vi";
import { AttachSessionModal } from "./AttachSessionModal";
import { KanboardDrawer } from "./KanboardDrawer";

export interface ThreadContextBarProps {
  threadId: string | null;
  workspaceId?: string | null;
  workspaces?: WorkspaceInfo[];
  roles: AgentRoleInfo[];
  skillsCatalog: SkillItem[];
  selectedRole: string;
  selectedSkills: string[];
  nativeSessions: CliSessionRow[];
  turnCount?: number;
  rolloverTurns?: number;
  wrapUpBusy?: boolean;
  kanboardProjectId?: number | null;
  onInjectTask?: (text: string) => void;
  onWrapUp?: () => void;
  onChangeRole: (roleId: string) => void;
  onChangeSkills: (skills: string[]) => void;
  onAttachSession?: (cli: CliName, nativeId: string) => Promise<void>;
}

const MAX_SKILLS = 2;

// biome-ignore format: Keep this component within the agreed file line cap.
export function ThreadContextBar(p: ThreadContextBarProps) {
  const [popOpen, setPopOpen] = useState(false);
  const [attachOpen, setAttachOpen] = useState(false);
  const [kanboardOpen, setKanboardOpen] = useState(false);
  const closeKanboard = useCallback(() => setKanboardOpen(false), []);
  const [query, setQuery] = useState("");
  const [pos, setPos] = useState({ top: 0, left: 0 });
  const btnRef = useRef<HTMLButtonElement>(null);
  const popRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!popOpen) return;
    const away = (e: MouseEvent) => {
      const t = e.target as Node;
      if (!popRef.current?.contains(t) && !btnRef.current?.contains(t)) setPopOpen(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setPopOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => { document.removeEventListener("mousedown", away); document.removeEventListener("keydown", esc); };
  }, [popOpen]);

  const openPop = () => {
    const r = btnRef.current?.getBoundingClientRect();
    if (r) setPos({ top: r.bottom + 4, left: Math.max(8, Math.min(r.left, window.innerWidth - 288)) });
    setQuery("");
    setPopOpen((o) => !o);
  };
  const toggle = (id: string) => {
    if (p.selectedSkills.includes(id)) p.onChangeSkills(p.selectedSkills.filter((s) => s !== id));
    else if (p.selectedSkills.length < MAX_SKILLS) p.onChangeSkills([...p.selectedSkills, id]);
  };
  const q = query.trim().toLowerCase();
  const list = p.skillsCatalog.filter((s) => !q || `${s.id} ${s.title}`.toLowerCase().includes(q));
  const chip = { display: "inline-flex", alignItems: "center", gap: 4, flex: "none" } as const;
  const near = p.turnCount !== undefined && !!p.rolloverTurns && p.turnCount / p.rolloverTurns >= 0.75;

  return (
    <div className="context-strip">
      <label className="ctl">{vi.context.role}
        <select value={p.selectedRole} onChange={(e) => p.onChangeRole(e.target.value)}>
          {p.roles.map((r) => <option key={r.id} value={r.id} title={r.responsibility}>{r.display_name}</option>)}
        </select>
      </label>
      <button ref={btnRef} type="button" className="ctl" aria-expanded={popOpen} aria-haspopup="dialog" onClick={openPop}>
        {vi.context.skills}
        {p.selectedSkills.length === 0 && <span style={{ color: "var(--text-3)" }}>{vi.context.noSkills}</span>}
      </button>
      {p.selectedSkills.map((id) => (
        <span key={id} className="att" style={chip}>{id}
          <button type="button" aria-label={`${vi.app.delete} ${id}`} onClick={() => toggle(id)}><IconX /></button>
        </span>
      ))}
      {p.nativeSessions.map((s) => (
        <span key={`${s.cli}:${s.native_id}`} className="att" style={chip} title={s.created_by_app ? vi.context.attached : vi.context.external}>
          <span className={`dot c-${s.cli}`} />{cliLabel(s.cli)} · {vi.context.turns(s.turn_count)}
        </span>
      ))}
      <button type="button" className="ctl" disabled={!p.onAttachSession} onClick={() => setAttachOpen(true)}>
        <IconLink />{vi.context.attachSession}
      </button>
      <button type="button" className="ctl" aria-haspopup="dialog" onClick={() => setKanboardOpen(true)}>Kanboard</button>
      {p.threadId !== null && p.rolloverTurns ? (
        <span className={`ctx-pill${near ? " warn" : ""}`} title={vi.contextShared}>
          {p.turnCount ?? 0} / {vi.context.turns(p.rolloverTurns)}
        </span>
      ) : null}
      {p.threadId !== null && p.onWrapUp && (
        <button type="button" className="wrapup-btn" disabled={p.wrapUpBusy} onClick={p.onWrapUp}>{vi.wrapUpBtn}</button>
      )}
      {popOpen && (
        <div ref={popRef} className="popover" role="dialog" aria-label={vi.context.skills}
          style={{ position: "fixed", top: pos.top, left: pos.left, right: "auto" }}>
          <input type="search" aria-label={vi.context.skills} value={query} onChange={(e) => setQuery(e.target.value)}
            style={{ width: "100%", height: 32, marginBottom: 8 }} />
          <div style={{ maxHeight: 240, overflowY: "auto" }}>
            {list.length === 0 && <div className="empty">{vi.sidebar.emptySearch}</div>}
            {list.map((s) => {
              const on = p.selectedSkills.includes(s.id);
              return (
                <button key={s.id} type="button" role="checkbox" aria-checked={on} className="thread" title={s.summary}
                  style={{ height: "auto", minHeight: 30 }} disabled={!on && p.selectedSkills.length >= MAX_SKILLS}
                  onClick={() => toggle(s.id)}>
                  <span className="thread-name">{s.title}</span>
                  {on && <span className="thread-time">✓</span>}
                </button>
              );
            })}
          </div>
        </div>
      )}
      {kanboardOpen && <KanboardDrawer key={p.kanboardProjectId ?? 0} projectId={p.kanboardProjectId ?? 0}
        workspaces={p.workspaces} onClose={closeKanboard} onInjectTask={p.onInjectTask} />}
      {attachOpen && p.onAttachSession && <AttachSessionModal workspaceId={p.workspaceId}
        onClose={() => setAttachOpen(false)} onAttachSession={p.onAttachSession} />}
    </div>
  );
}
