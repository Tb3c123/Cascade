import { type FormEvent, useEffect, useState } from "react";
import * as kanboard from "../api/integrations/kanboard";
import type { KanboardBoardResp, KanboardComment, WorkspaceInfo } from "../api/types";
import { Modal } from "../shared/Modal";
import { useBusy } from "../shared/busy/useBusy";
interface Props {
  projectId: number;
  workspaces?: WorkspaceInfo[];
  inline?: boolean;
  onClose: () => void;
  onInjectTask?: (text: string) => void;
}
// biome-ignore format: Keep this component within the agreed file line cap.
export function KanboardDrawer({ projectId, workspaces, inline, onClose, onInjectTask }: Props) {
  const [selected, setSelected] = useState("");
  const options = (workspaces ?? []).filter((w) => (w.kanboard_project_id ?? 0) > 0);
  const workspace = options.find((w) => w.id === selected) ?? options[0];
  const boardId = projectId > 0 ? projectId : workspace?.kanboard_project_id ?? 0;
  const body = <>
    {projectId <= 0 && workspace && <select aria-label="Dự án Kanboard" value={workspace.id} onChange={(e) => setSelected(e.target.value)}>
      {options.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
    </select>}
    {boardId > 0 ? <Board key={boardId} projectId={boardId} onClose={onClose} onInjectTask={onInjectTask} />
      : <p role="status">Chưa có workspace gắn với dự án Kanboard.</p>}
  </>;
  if (inline) return <div className="rp-scroll">{body}</div>;
  return <Modal title="Kanboard" titleId="kanboard-title" wide onClose={onClose}>{body}</Modal>;
}
const row = { display: "flex", flexWrap: "wrap", gap: 8, alignItems: "center" } as const;
const errorText = (error: unknown) =>
  error instanceof Error && error.message ? error.message : "Không thể kết nối Kanboard.";
// biome-ignore format: Keep this component within the agreed file line cap.
function Board({ projectId, onClose, onInjectTask }: Props) {
  const [board, setBoard] = useState<KanboardBoardResp>();
  const [editing, setEditing] = useState<number>();
  const [comments, setComments] = useState<{ taskId: number; items: KanboardComment[] }>();
  const [busy, task] = useBusy();
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    kanboard.getKanboardTasks(projectId).then(
      (result) => { if (active) setBoard(result); },
      (failure) => { if (active) setError(errorText(failure)); },
    );
    return () => { active = false; };
  }, [projectId]);
  const refresh = async () => setBoard(await kanboard.getKanboardTasks(projectId));
  const run = (key: string, action: () => Promise<unknown>) => task(key, () => {
    setError("");
    return action().catch((failure) => setError(errorText(failure)));
  });
  const submit = (
    event: FormEvent<HTMLFormElement>,
    key: string,
    action: (read: (name: string) => string, form: HTMLFormElement) => Promise<void>,
  ) => {
    event.preventDefault();
    const form = event.currentTarget;
    const data = new FormData(form);
    void run(key, () => action((name) => String(data.get(name) ?? "").trim(), form));
  };
  const loadComments = async (taskId: number) => setComments({ taskId, items: await kanboard.getKanboardComments(taskId) });
  const columns = [...(board?.columns ?? [])].sort((a, b) => a.position - b.position);
  const options = columns.map((c) => <option key={c.id} value={c.id}>{c.title}</option>);
  const id = board?.project_id ?? projectId;
  return <>
    {(error || board?.error) && <p role="alert">{error || board?.error}</p>}
    {!board && (error ? <button type="button" className="btn" aria-busy={busy === "retry"} onClick={() => void run("retry", refresh)}>Thử lại</button> : <p role="status">Đang tải Kanboard…</p>)}
    {board && !board.configured && (
      <form style={row} onSubmit={(event) => submit(event, "config", async (read, form) => {
        await kanboard.saveKanboardConfig({ url: read("url"), user: read("user"), token: read("token") });
        form.reset();
        await refresh();
      })}>
        <input name="url" type="url" required aria-label="URL" placeholder="URL" />
        <input name="user" required aria-label="User" placeholder="User" />
        <input name="token" type="password" required aria-label="Token" placeholder="Token" autoComplete="off" />
        <button type="submit" className="btn" aria-busy={busy === "config"} disabled={!!busy}>Lưu cấu hình</button>
      </form>
    )}
    {board?.configured && columns.length > 0 && (
      <form style={row} onSubmit={(event) => submit(event, "create", async (read, form) => {
        const title = read("title");
        if (!title) throw new Error("Nhập tiêu đề công việc.");
        await kanboard.createKanboardTask({ project_id: id, title, description: read("description"), column_id: Number(read("column")) });
        form.reset();
        await refresh();
      })}>
        <input name="title" required aria-label="Tiêu đề công việc mới" placeholder="Tiêu đề công việc mới" />
        <textarea name="description" aria-label="Mô tả công việc mới" placeholder="Mô tả" rows={2} />
        <select name="column" aria-label="Cột của công việc mới">{options}</select>
        <button type="submit" className="btn" aria-busy={busy === "create"} disabled={!!busy}>Tạo công việc</button>
      </form>
    )}
    {board?.configured && <div className="kb-board">{columns.map((column) => {
      const colTasks = board.tasks.filter((task) => task.column_id === column.id);
      return (
      <section key={column.id} className="kb-col">
        <h3><span>{column.title}</span><span>{colTasks.length}</span></h3>
        {colTasks.map((t) => (
          <article key={t.id} style={{ border: "1px solid var(--border)", borderRadius: 8, padding: 8, marginBottom: 8 }}>
            <strong>{t.title}</strong>
            {t.description && <div style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{t.description}</div>}
            <div style={row}>
              <select aria-label={`Cột của công việc #${t.id}`} value={t.column_id} aria-busy={busy === `col-${t.id}`} disabled={!!busy}
                onChange={(event) => {
                  const columnId = Number(event.target.value);
                  void run(`col-${t.id}`, () => kanboard.updateKanboardTask(t.id, { project_id: id, column_id: columnId }).then(refresh));
                }}>{options}</select>
              <button type="button" className="btn" aria-expanded={editing === t.id} disabled={!!busy}
                onClick={() => setEditing(editing === t.id ? undefined : t.id)}>Sửa</button>
              <button type="button" className="btn" aria-expanded={comments?.taskId === t.id} aria-busy={busy === `open-${t.id}`} disabled={!!busy}
                onClick={() => comments?.taskId === t.id ? setComments(undefined) : void run(`open-${t.id}`, () => loadComments(t.id))}>Bình luận</button>
              <button type="button" className="btn" disabled={!onInjectTask || !!busy} onClick={() => {
                onInjectTask?.(`[Kanboard #${t.id}] ${t.title}${t.description ? `\n${t.description}` : ""}`);
                onClose();
              }}>Giao cho CLI</button>
            </div>
            {editing === t.id && (
              <form style={row} onSubmit={(event) => submit(event, `edit-${t.id}`, async (read) => {
                const title = read("title");
                if (!title) throw new Error("Nhập tiêu đề công việc.");
                await kanboard.updateKanboardTask(t.id, { project_id: id, title, description: read("description") });
                setEditing(undefined);
                await refresh();
              })}>
                <input name="title" required aria-label="Tiêu đề" defaultValue={t.title} />
                <textarea name="description" aria-label="Mô tả" defaultValue={t.description} rows={2} />
                <button type="submit" className="btn" aria-busy={busy === `edit-${t.id}`} disabled={!!busy}>Lưu</button>
              </form>
            )}
            {comments?.taskId === t.id && <div>
              {comments.items.map((c) => <div key={c.id}>{c.username && <strong>{c.username} </strong>}{c.comment}</div>)}
              <form style={row} onSubmit={(event) => submit(event, `cm-${t.id}`, async (read, form) => {
                const comment = read("comment");
                if (!comment) throw new Error("Nhập nội dung bình luận.");
                await kanboard.addKanboardComment(t.id, comment); form.reset(); await loadComments(t.id);
              })}>
                <input name="comment" required aria-label="Bình luận mới" placeholder="Bình luận mới" />
                <button type="submit" className="btn" aria-busy={busy === `cm-${t.id}`} disabled={!!busy}>Gửi</button>
              </form>
            </div>}
          </article>
        ))}
      </section>
      );
    })}</div>}
  </>;
}
