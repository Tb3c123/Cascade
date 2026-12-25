import { useState } from "react";
import { roomApi } from "../../api/roomIssues";
import type { RoomSnapshot, RoomTarget, RoomWsEvent } from "../../api/rooms";
import { KanboardImportPicker } from "../KanboardImportPicker";
import { hasKanbanTask, kanbanRef, kanbanTitle } from "../roomTools";
import { useAction } from "../useAction";
import { CreateIssueModal } from "./CreateIssueModal";
import { IssueCard } from "./IssueCard";
import { PRIORITIES, assigneeName, filterIssues, groupByStatus } from "./issueModel";

interface Props { room: RoomTarget; snap: RoomSnapshot; kanboardProjectId: number; apply: (ev: RoomWsEvent) => void; onOpen: (id: string) => void }

export function IssueBoard({ room, snap, kanboardProjectId, apply, onOpen }: Props) {
  const [list, setList] = useState(false);
  const [priority, setPriority] = useState("");
  const [assignee, setAssignee] = useState("");
  const [creating, setCreating] = useState(false);
  const { busy, error, run } = useAction();
  const issues = snap.issues ?? [];
  const agents = snap.agents ?? [];
  const columns = groupByStatus(filterIssues(issues, priority, assignee));

  return (
    <div className="tm-fill">
      <div className="tm-top tm-wrap">
        <b>Issues</b>
        <fieldset className="tm-seg" aria-label="Kiểu hiển thị">
          <button type="button" aria-pressed={!list} onClick={() => setList(false)}>Board</button>
          <button type="button" aria-pressed={list} onClick={() => setList(true)}>Danh sách</button>
        </fieldset>
        <select aria-label="Lọc ưu tiên" value={priority} onChange={(e) => setPriority(e.target.value)}>
          <option value="">Mọi ưu tiên</option>
          {PRIORITIES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
        </select>
        <select aria-label="Lọc người phụ trách" value={assignee} onChange={(e) => setAssignee(e.target.value)}>
          <option value="">Mọi người phụ trách</option>
          {agents.map((a) => <option key={a.id} value={`a:${a.id}`}>{a.name} (Agent)</option>)}
          {snap.members.map((m) => <option key={m.id} value={`m:${m.id}`}>{m.display_name}</option>)}
        </select>
        <span className="tm-grow" />
        {kanboardProjectId > 0 && (
          <KanboardImportPicker projectId={kanboardProjectId} tasks={issues} busy={busy}
            onPick={(task) => { if (!hasKanbanTask(issues, task.id)) void run(async () => apply({ type: "issue_upserted", issue: await roomApi.createIssue(room, { title: kanbanTitle(task), external_ref: kanbanRef(task.id), status: "todo" }) })); }} />
        )}
        <button type="button" className="btn primary" onClick={() => setCreating(true)}>+ Tạo Issue</button>
      </div>
      {error && <p role="alert" className="tm-error">{error}</p>}
      <div className={list ? "tm-list-view" : "tm-board"}>
        {columns.filter((c) => !list || c.items.length > 0).map((c) => (
          <section key={c.status} className={`tm-col ${c.status}`} aria-label={c.label}>
            <h2 className="tm-grp">{c.label} {c.items.length}</h2>
            {c.items.map((i) => <IssueCard key={i.id} issue={i} runs={snap.runs ?? []} assignee={assigneeName(i, agents, snap.members)} onOpen={onOpen} />)}
          </section>
        ))}
        {list && columns.every((c) => c.items.length === 0) && <p className="tm-muted">Không có Issue nào.</p>}
      </div>
      {creating && <CreateIssueModal room={room} apply={apply} onClose={() => setCreating(false)} />}
    </div>
  );
}
