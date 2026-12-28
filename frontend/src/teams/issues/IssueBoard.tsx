import { useState } from "react";
import { roomApi } from "../../api/roomIssues";
import type { RoomSnapshot } from "../../api/rooms";
import { KanboardImportPicker } from "../KanboardImportPicker";
import { hasKanbanTask, kanbanRef, kanbanTitle } from "../roomTools";
import { useAction } from "../useAction";
import { type AlertProps, BoardAlerts } from "./BoardAlerts";
import { CreateIssueModal } from "./CreateIssueModal";
import { IssueCard } from "./IssueCard";
import { PRIORITIES, assigneeName, filterIssues, groupByStatus } from "./issueModel";

interface Props extends AlertProps { snap: RoomSnapshot; kanboardProjectId: number }

export function IssueBoard({ snap, kanboardProjectId, ...alerts }: Props) {
  const { room, apply, onOpen } = alerts;
  const [list, setList] = useState(false);
  const [priority, setPriority] = useState("");
  const [assignee, setAssignee] = useState("");
  const [projectId, setProjectId] = useState("");
  const [creating, setCreating] = useState(false);
  const { busy, error, run } = useAction();
  const projects = snap.projects ?? [];
  const issues = (snap.issues ?? []).filter((i) => !projectId || (i.project_id ?? "") === projectId);
  const columns = groupByStatus(filterIssues(issues, priority, assignee));

  return (
    <div className="tm-fill">
      <div className="tm-top tm-filters">
        <div className="tm-filterscroll">
          <fieldset className="tm-seg" aria-label="Kiểu hiển thị">
            <button type="button" aria-pressed={!list} onClick={() => setList(false)}>Board</button>
            <button type="button" aria-pressed={list} onClick={() => setList(true)}>Danh sách</button>
          </fieldset>
          <select aria-label="Lọc ưu tiên" value={priority} onChange={(e) => setPriority(e.target.value)}>
            <option value="">Mọi ưu tiên</option>
            {PRIORITIES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
          </select>
          <select aria-label="Lọc máy phụ trách" value={assignee} onChange={(e) => setAssignee(e.target.value)}>
            <option value="">Mọi máy phụ trách</option>
            {snap.members.map((m) => <option key={m.id} value={m.id}>{m.display_name}</option>)}
          </select>
          {projects.length > 0 && (
            <select aria-label="Lọc Project" value={projectId} onChange={(e) => setProjectId(e.target.value)}>
              <option value="">Mọi Project</option>
              {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
            </select>
          )}
          <span className="tm-grow" />
          {kanboardProjectId > 0 && (
            <KanboardImportPicker projectId={kanboardProjectId} tasks={issues} busy={busy}
              onPick={(task) => { if (!hasKanbanTask(issues, task.id)) void run(async () => apply({ type: "issue_upserted", issue: await roomApi.createIssue(room, { title: kanbanTitle(task), external_ref: kanbanRef(task.id), status: "todo" }) })); }} />
          )}
        </div>
        <button type="button" className="btn primary" onClick={() => setCreating(true)}>+ Tạo việc</button>
      </div>
      {error && <p role="alert" className="tm-error">{error}</p>}
      <BoardAlerts {...alerts} />
      <div className={list ? "tm-list-view" : "tm-board"}>
        {columns.filter((c) => !list || c.items.length > 0).map((c) => (
          <section key={c.status} className={`tm-col ${c.status}`} aria-label={c.label}>
            <h2 className="tm-grp">{c.label} {c.items.length}</h2>
            {c.items.map((i) => <IssueCard key={i.id} issue={i} runs={snap.runs ?? []} assignee={assigneeName(i, snap.members)} onOpen={onOpen} />)}
          </section>
        ))}
        {list && columns.every((c) => c.items.length === 0) && <p className="tm-muted">Không có Issue nào.</p>}
      </div>
      {creating && <CreateIssueModal room={room} members={snap.members} projects={projects} apply={apply} onClose={() => setCreating(false)} />}
    </div>
  );
}
