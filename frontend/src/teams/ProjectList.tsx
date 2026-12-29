import { useState } from "react";
import {
  type LocalProject,
  type RoomProject,
  deleteProject,
  mappedWorkspace,
  setLocalProject,
  updateProject,
} from "../api/roomProjects";
import type { RoomWsEvent } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { CloneProject } from "./CloneProject";
import { ProjectForm } from "./ProjectForm";
import type { RoomEntry } from "./TeamsView";
import { pushModeLabel } from "./gitModes";
import { useAction } from "./useAction";
import { cloneKey, forgetClone } from "./useClone";

interface Props {
  room: RoomEntry;
  projects: RoomProject[];
  localProjects: LocalProject[];
  workspaces: WorkspaceInfo[];
  apply: (ev: RoomWsEvent) => void;
  onLocalChange: () => void;
}

/** Không trùng được với id Project (luôn có tiền tố `pj`). */
const NEW = "new";

/** Kho Git phụ theo Project (Host thêm/sửa, mọi máy gắn thư mục cục bộ). */
export function ProjectList({ room, projects, localProjects, workspaces, apply, onLocalChange }: Props) {
  const [editing, setEditing] = useState("");
  const { busy, error, run } = useAction();
  const isHost = !room.joinedId;
  const close = () => setEditing("");
  const sorted = [...projects].sort((a, b) => Number(!!a.archived_at) - Number(!!b.archived_at));

  const mapLocal = (projectId: string, workspaceId: string) =>
    void run(async () => {
      await setLocalProject({
        joined_room_id: room.joinedId,
        room_id: room.joinedId ? undefined : room.roomId,
        project_id: projectId,
        workspace_id: workspaceId,
      });
      forgetClone(cloneKey(room.hostUrl, room.roomId, projectId));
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
    <section className="tm-panel" aria-label="Kho Git phụ / Project">
      <div className="tm-panelrow">
        <h3>Kho Git phụ / Project ({projects.length})</h3>
        {isHost && editing !== NEW && <button type="button" className="btn tm-outline" onClick={() => setEditing(NEW)}>+ Thêm Project</button>}
      </div>
      {projects.length === 0 && (
        <p className="tm-muted">
          Phòng chỉ dùng 1 kho Git thì không cần thêm.{isHost && " Bấm + Thêm Project nếu phòng làm nhiều kho mã khác nhau."}
        </p>
      )}
      {isHost && editing === NEW && <ProjectForm target={room} apply={apply} onClose={close} />}
      {error && <p role="alert" className="tm-error">{error}</p>}
      {sorted.length > 0 && (
        <ul className="tm-cards">
          {sorted.map((p) => isHost && editing === p.id ? (
            <li key={p.id} className="tm-card"><ProjectForm target={room} project={p} apply={apply} onClose={close} /></li>
          ) : (
            <li key={p.id} className={`tm-card${p.archived_at ? " tm-archived" : ""}`}>
              <div className="tm-panelrow">
                <div className="tm-cardname">
                  <strong>{p.name}</strong>
                  <span className="tm-chip">{p.git_base_branch} · {pushModeLabel(p.git_push_mode)}</span>
                  {p.archived_at && <span className="tm-badge">Đã lưu trữ</span>}
                </div>
                {isHost && (
                  <div className="tm-cardacts">
                    <button type="button" className="btn ghost" disabled={busy} onClick={() => setEditing(p.id)}>Sửa</button>
                    <button type="button" className="btn ghost" disabled={busy} onClick={() => archive(p)}>{p.archived_at ? "Mở lại" : "Lưu trữ"}</button>
                    <button type="button" className="btn ghost tm-danger" disabled={busy} onClick={() => remove(p)}>Xóa</button>
                  </div>
                )}
              </div>
              <CloneProject hostUrl={room.hostUrl} roomId={room.roomId} projectId={p.id} url={p.git_repo_url} branch={p.git_base_branch}
                workspaceId={mappedWorkspace(localProjects, room.hostUrl, room.roomId, p.id)} />
              <label className="tm-field">
                <span>Thư mục trên máy này</span>
                <select value={mappedWorkspace(localProjects, room.hostUrl, room.roomId, p.id)} disabled={busy} onChange={(e) => mapLocal(p.id, e.target.value)}>
                  <option value="">Chưa gắn thư mục cục bộ</option>
                  {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
                </select>
              </label>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
