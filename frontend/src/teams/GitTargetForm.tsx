import { type FormEvent, type ReactNode, useState } from "react";
import { type GitTargetInput, updateGit } from "../api/roomV2";
import type { RoomTarget, RoomWsEvent, TeamRoom } from "../api/rooms";
import { GitFields } from "./GitFields";
import { useAction } from "./useAction";

interface Props { target: RoomTarget; room: TeamRoom; readOnly: boolean; apply: (ev: RoomWsEvent) => void; children?: ReactNode }

/** Git mặc định của phòng: nơi các máy đẩy mã. Host sửa, Member chỉ xem. */
export function GitTargetForm({ target, room, readOnly, apply, children }: Props) {
  const saved: GitTargetInput = {
    git_repo_url: room.git_repo_url ?? "",
    git_base_branch: room.git_base_branch || "main",
    git_push_mode: room.git_push_mode || "branch",
  };
  const [value, setValue] = useState(saved);
  const { busy, error, run } = useAction();
  const next: GitTargetInput = {
    git_repo_url: value.git_repo_url.trim(),
    git_base_branch: value.git_base_branch.trim() || "main",
    git_push_mode: value.git_push_mode,
  };
  const dirty = next.git_repo_url !== saved.git_repo_url || next.git_base_branch !== saved.git_base_branch || next.git_push_mode !== saved.git_push_mode;
  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => apply({ type: "room_updated", room: await updateGit(target, next) }));
  };
  return (
    <form className="tm-panel" onSubmit={submit} aria-label="Git mặc định của phòng">
      <div className="tm-panelhead">
        <h3>Git mặc định của phòng</h3>
        <p className="tm-muted">Dùng cho ping trong Chat và việc không gắn Project</p>
      </div>
      <GitFields value={value} onChange={setValue} readOnly={readOnly} warnEmptyRepo />
      {error && <p role="alert" className="tm-error">{error}</p>}
      {readOnly ? <p className="tm-muted">Chỉ Host sửa được cấu hình này.</p> : (
        <div className="tm-panelactions">
          {!dirty && <span role="status" className="tm-muted">Đang dùng cấu hình này.</span>}
          <button type="submit" className="btn primary" disabled={busy || !dirty}>{busy ? "Đang lưu…" : "Lưu cấu hình"}</button>
        </div>
      )}
      {children}
    </form>
  );
}
