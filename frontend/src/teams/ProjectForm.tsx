import { type FormEvent, useEffect, useRef, useState } from "react";
import { type RoomProject, createProject, updateProject } from "../api/roomProjects";
import type { GitTargetInput } from "../api/roomV2";
import type { RoomTarget, RoomWsEvent } from "../api/rooms";
import { GitFields } from "./GitFields";
import { useAction } from "./useAction";

interface Props {
  target: RoomTarget;
  project?: RoomProject;
  apply: (ev: RoomWsEvent) => void;
  onClose: () => void;
}

/** Tạo mới hoặc sửa một Project; đóng form là bỏ hết giá trị đang gõ. */
export function ProjectForm({ target, project, apply, onClose }: Props) {
  const [name, setName] = useState(project?.name ?? "");
  const [git, setGit] = useState<GitTargetInput>({
    git_repo_url: project?.git_repo_url ?? "",
    git_base_branch: project?.git_base_branch ?? "main",
    git_push_mode: project?.git_push_mode ?? "branch",
  });
  const { busy, error, run } = useAction();
  const first = useRef<HTMLInputElement>(null);
  useEffect(() => first.current?.focus(), []);

  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      const req = {
        name: name.trim(),
        git_repo_url: git.git_repo_url.trim(),
        git_base_branch: git.git_base_branch.trim() || "main",
        git_push_mode: git.git_push_mode,
      };
      const saved = project ? await updateProject(target, project.id, req) : await createProject(target, req);
      apply({ type: "project_upserted", project: saved });
      onClose();
    });
  };

  return (
    <form className="tm-pform" onSubmit={submit} aria-label={project ? `Sửa Project ${project.name}` : "Thêm Project"}>
      <label className="tm-field">
        <span>Tên Project</span>
        <input ref={first} value={name} required maxLength={80} placeholder="vd: backend" onChange={(e) => setName(e.target.value)} />
      </label>
      <GitFields value={git} onChange={setGit} readOnly={false} repoRequired={git.git_push_mode !== "local"} />
      {error && <p role="alert" className="tm-error">{error}</p>}
      <div className="tm-panelactions">
        <button type="button" className="btn ghost" disabled={busy} onClick={onClose}>Hủy</button>
        <button type="submit" className="btn primary" disabled={busy || !name.trim()}>
          {busy ? "Đang lưu…" : project ? "Lưu" : "+ Thêm Project"}
        </button>
      </div>
    </form>
  );
}
