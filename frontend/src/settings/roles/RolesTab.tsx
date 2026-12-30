import { useEffect, useRef, useState } from "react";
import type { WorkspaceInfo } from "../../api/types";
import { listWorkspaces } from "../../api/workspace";
import { visibleWorkspaces } from "../../sidebar/threadList";
import { RoleEditor } from "./RoleEditor";
import { RoleList } from "./RoleList";
import { rolesText as t } from "./text";
import { useRoles } from "./useRoles";
import "./roles.css";
import "./roleEditor.css";

/** Tab Cài đặt "Đội hình & Vai trò": tự lưu từng vai, không dùng thanh lưu chung. */
export function RolesTab() {
  const [workspaces, setWorkspaces] = useState<WorkspaceInfo[]>([]);
  const [wsId, setWsId] = useState("");
  const roles = useRoles(wsId);
  const editorRef = useRef<HTMLDivElement>(null);
  const editingKey = roles.editing ? (roles.editing.isNew ? "+" : roles.editing.draft.id) : "";

  useEffect(() => {
    listWorkspaces().then(visibleWorkspaces).then(setWorkspaces, () => setWorkspaces([]));
  }, []);
  useEffect(() => {
    if (editingKey && window.matchMedia("(max-width: 900px)").matches) editorRef.current?.scrollIntoView({ block: "start" });
  }, [editingKey]);

  const changeScope = (next: string) => {
    if (next !== wsId && roles.mayLeave()) setWsId(next);
  };

  return (
    <section className="roles-tab" aria-label={t.tab}>
      <header className="roles-head">
        <div>
          <h2>{t.tab}</h2>
          <p>{t.intro}</p>
        </div>
        <div className="roles-bar">
          <div className="roles-scope">
            <button type="button" aria-pressed={!wsId} onClick={() => changeScope("")}>{t.global}</button>
            <button type="button" aria-pressed={!!wsId} disabled={!workspaces.length}
              onClick={() => changeScope(wsId || workspaces[0].id)}>
              {workspaces.length ? t.project : t.noProjects}
            </button>
          </div>
          {wsId && (
            <select aria-label={t.pickProject} value={wsId} onChange={(e) => changeScope(e.target.value)}>
              {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
            </select>
          )}
          <button type="button" className="btn primary" disabled={roles.loading || roles.busy} onClick={roles.create}>{t.add}</button>
          <button type="button" className="btn ghost roles-outline" disabled={roles.loading || roles.busy} onClick={roles.resetAll}>{t.resetAll}</button>
        </div>
      </header>
      {roles.error && <p className="roles-msg err" role="alert">{roles.error}</p>}
      {roles.notice && <p className="roles-msg ok" role="status">{roles.notice}</p>}
      {roles.loading ? <p className="empty">{t.loading}</p> : (
        <div className="roles-layout">
          <RoleList items={roles.items} selectedId={roles.editing?.isNew ? "" : editingKey} onSelect={roles.select} />
          <div ref={editorRef} className="roles-panel">
            {roles.editing ? (
              <RoleEditor key={editingKey} draft={roles.editing.draft} isNew={roles.editing.isNew}
                items={roles.items} maxBytes={roles.maxBytes} busy={roles.busy} workspaceId={wsId}
                onChange={roles.change} onSave={roles.save} onReset={roles.reset} onDelete={roles.remove} />
            ) : <p className="empty">{t.pickRole}</p>}
          </div>
        </div>
      )}
    </section>
  );
}
