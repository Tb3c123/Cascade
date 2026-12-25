import { type FormEvent, useState } from "react";
import { type RoomSnapshot, type RoomTask, type RoomWsEvent, type TaskStatus, createTask, errorText, updateTask } from "../api/rooms";
import { KanboardImportPicker } from "./KanboardImportPicker";
import { safeLink } from "./roomEvents";
import { hasKanbanTask, kanbanTitle } from "./roomTools";
import type { RoomEntry } from "./TeamsView";

const LABEL: Record<TaskStatus, string> = { todo: "Chờ", doing: "Đang làm", done: "Xong" };
const NEXT: Record<TaskStatus, TaskStatus> = { todo: "doing", doing: "done", done: "todo" };

export function RoomTasksPane({ room, snap, kanboardProjectId, apply }: { room: RoomEntry; snap: RoomSnapshot; kanboardProjectId: number; apply: (ev: RoomWsEvent) => void }) {
  const [title, setTitle] = useState("");
  const [assignee, setAssignee] = useState("");
  const [busy, setBusy] = useState("");
  const [error, setError] = useState("");

  const run = async (key: string, job: () => Promise<RoomTask>) => {
    if (busy) return false;
    setBusy(key);
    try {
      apply({ type: "task_upserted", task: await job() });
      setError("");
      return true;
    } catch (e) {
      setError(errorText(e));
      return false;
    } finally {
      setBusy("");
    }
  };
  const add = async (e: FormEvent) => {
    e.preventDefault();
    if (!title.trim()) return;
    if (await run("new", () => createTask(room, { title: title.trim(), assignee: assignee || undefined }))) setTitle("");
  };

  return (
    <aside className="tm-tasks" aria-label="Bảng việc chung">
      <h2 className="tm-grp">Bảng việc chung ({snap.tasks.length})</h2>
      {kanboardProjectId > 0 && (
        <KanboardImportPicker projectId={kanboardProjectId} tasks={snap.tasks} busy={!!busy}
          onPick={(task) => { if (!hasKanbanTask(snap.tasks, task.id)) void run(`kb:${task.id}`, () => createTask(room, { title: kanbanTitle(task) })); }} />
      )}
      <form className="tm-new" onSubmit={add}>
        <input aria-label="Tiêu đề việc" placeholder="Việc mới…" maxLength={300} value={title} onChange={(e) => setTitle(e.target.value)} />
        <div className="tm-row">
          <select aria-label="Người nhận việc" value={assignee} onChange={(e) => setAssignee(e.target.value)}>
            <option value="">Chưa giao</option>
            {[...new Set(snap.members.map((m) => m.display_name))].map((n) => <option key={n} value={n}>{n}</option>)}
          </select>
          <button type="submit" className="btn primary" disabled={!!busy || !title.trim()}>Tạo việc</button>
        </div>
      </form>
      {error && <p role="alert" className="tm-error">{error}</p>}
      {snap.tasks.length === 0 && <p className="tm-muted">Chưa có việc nào.</p>}
      <ul className="tm-cards">
        {snap.tasks.map((t) => {
          const report = safeLink(t.report_url, room.hostUrl || location.origin);
          return (
            <li key={t.id} className={`tm-card ${t.status}`}>
              <span>{t.title}</span>
              <div className="tm-meta">
                <button type="button" className="tm-status" disabled={!!busy} title={`Chuyển sang “${LABEL[NEXT[t.status]]}”`}
                  onClick={() => void run(t.id, () => updateTask(room, t.id, { status: NEXT[t.status] }))}>{LABEL[t.status]}</button>
                {t.assignee && <span className="tm-chip">{t.assignee}</span>}
                {t.branch && <code className="tm-chip">⎇ {t.branch}</code>}
                {report && <a href={report} target="_blank" rel="noopener noreferrer">Báo cáo</a>}
              </div>
            </li>
          );
        })}
      </ul>
    </aside>
  );
}
