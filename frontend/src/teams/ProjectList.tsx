import { type FormEvent, useState } from "react";
import {
  type LocalProject,
  type RoomProject,
  createProject,
  deleteProject,
  mappedWorkspace,
  setLocalProject,
  updateProject,
} from "../api/roomProjects";
import type { PushMode, RoomWsEvent } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import type { RoomEntry } from "./TeamsView";
import { useAction } from "./useAction";

interface Props {
  room: RoomEntry;
  projects: RoomProject[];
  localProjects: LocalProject[];
  workspaces: WorkspaceInfo[];
  apply: (ev: RoomWsEvent) => void;
  onLocalChange: () => void;
}

/** Danh sách Project trong Room (Host quản lý Git Target, mọi máy map thư mục cục bộ). */
export function ProjectList({ room, projects, localProjects, workspaces, apply, onLocalChange }: Props) {
  const [name, setName] = useState("");
  const [repo, setRepo] = useState("");
  const [base, setBase] = useState("main");
  const [mode, setMode] = useState<PushMode>("branch");
  const { busy, error, run } = useAction();
  const isHost = !room.joinedId;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      const created = await createProject(room, {
        name: name.trim(),
        git_repo_url: repo.trim(),
        git_base_branch: base.trim() || "main",
        git_push_mode: mode,
      });
      apply({ type: "project_upserted", project: created });
      setName("");
      setRepo("");
    });
  };

  const mapLocal = (projectId: string, workspaceId: string) =>
    void run(async () => {
      await setLocalProject({
        joined_room_id: room.joinedId,
        room_id: room.joinedId ? undefined : room.roomId,
        project_id: projectId,
        workspace_id: workspaceId,
      });
      onLocalChange();
    });

  const archive = (p: RoomProject) =>
    void run(async () => {
      const next = await updateProject(room, p.id, { archived: !p.archived_at });
      apply({ type: "project_upserted", project: next });
    });

  const remove = (p: RoomProject) => {
    if (!window.confirm(`Xóa Project “${p.name}”? (Nếu đã có Issue sẽ báo lỗi, hãy dùng Lưu trữ.)`)) return;
    void run(async () => {
      await deleteProject(room, p.id);
      apply({ type: "project_deleted", project_id: p.id });
      onLocalChange();
    });
  };

  return (
    <section className="tm-block" aria-label="Project trong phòng">
      <h2 className="tm-grp">Project trong phòng ({projects.length})</h2>
      {projects.length === 0 && <p className="tm-muted">Chưa có Project riêng. Issue không gắn Project sẽ dùng Git Target mặc định của phòng.</p>}
      <ul className="tm-cards">
        {projects.map((p) => {
          const wsId = mappedWorkspace(localProjects, room.hostUrl, room.roomId, p.id);
          return (
            <li key={p.id} className="tm-card">
              <div className="tm-row">
                <strong>{p.name}</strong>
                {p.archived_at && <span className="tm-badge">Đã lưu trữ</span>}
                <span className="tm-muted">{p.git_base_branch} · {p.git_push_mode}</span>
              </div>
              {p.git_repo_url && <p className="tm-muted"><code>{p.git_repo_url}</code></p>}
              <div className="tm-row">
                <select aria-label={`Thư mục cục bộ cho ${p.name}`} value={wsId} disabled={busy} onChange={(e) => mapLocal(p.id, e.target.value)}>
                  <option value="">Chưa gắn thư mục cục bộ</option>
                  {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
                </select>
                {isHost && <button type="button" className="btn ghost" disabled={busy} onClick={() => archive(p)}>{p.archived_at ? "Mở lại" : "Lưu trữ"}</button>}
                {isHost && <button type="button" className="btn ghost tm-danger" disabled={busy} onClick={() => remove(p)}>Xóa</button>}
              </div>
            </li>
          );
        })}
      </ul>
      {isHost && (
        <form className="tm-form" onSubmit={submit}>
          <div className="tm-row">
            <input placeholder="Tên Project (vd: backend)" value={name} maxLength={80} onChange={(e) => setName(e.target.value)} required />
            <input placeholder="Nhánh gốc" value={base} maxLength={100} onChange={(e) => setBase(e.target.value)} />
            <select aria-label="Chế độ đẩy Git" value={mode} onChange={(e) => setMode(e.target.value as PushMode)}>
              <option value="branch">Nhánh riêng</option>
              <option value="pr">Tạo PR</option>
              <option value="local">Chỉ cục bộ</option>
            </select>
          </div>
          <div className="tm-row">
            <input placeholder="URL kho Git (bắt buộc trừ chế độ Chỉ cục bộ)" value={repo} maxLength={500} onChange={(e) => setRepo(e.target.value)} />
            <button type="submit" className="btn primary" disabled={busy || !name.trim()}>+ Thêm Project</button>
          </div>
        </form>
      )}
      {error && <p role="alert" className="tm-error">{error}</p>}
    </section>
  );
}
