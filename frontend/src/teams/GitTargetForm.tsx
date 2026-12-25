import { type FormEvent, useState } from "react";
import { updateGit } from "../api/roomV2";
import type { PushMode, RoomTarget, RoomWsEvent, TeamRoom } from "../api/rooms";
import { useAction } from "./useAction";

const PUSH_MODES: [PushMode, string][] = [["branch", "Tự push nhánh teams/<code>"], ["pr", "Push & tạo PR"], ["local", "Chỉ commit cục bộ"]];

interface Props { target: RoomTarget; room: TeamRoom; readOnly: boolean; apply: (ev: RoomWsEvent) => void }

/** Git Target của phòng: nơi các máy đẩy mã. Host sửa, Member chỉ xem. */
export function GitTargetForm({ target, room, readOnly, apply }: Props) {
  const [url, setUrl] = useState(room.git_repo_url ?? "");
  const [branch, setBranch] = useState(room.git_base_branch || "main");
  const [mode, setMode] = useState<PushMode>(room.git_push_mode || "branch");
  const { busy, error, run } = useAction();
  const submit = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      const next = await updateGit(target, { git_repo_url: url.trim(), git_base_branch: branch.trim() || "main", git_push_mode: mode });
      apply({ type: "room_updated", room: next });
    });
  };
  const dirty = url.trim() !== (room.git_repo_url ?? "") || branch.trim() !== (room.git_base_branch || "main") || mode !== (room.git_push_mode || "branch");
  return (
    <form className="tm-block tm-git" onSubmit={submit} aria-label="Git Target">
      <h3 className="tm-grp">Git Target · nơi các máy push mã sau khi làm xong</h3>
      <div className="tm-props">
        <label>Repo URL
          <input value={url} readOnly={readOnly} maxLength={500} placeholder="https://github.com/to-chuc/du-an.git" onChange={(e) => setUrl(e.target.value)} />
        </label>
        <label>Base branch
          <input value={branch} readOnly={readOnly} maxLength={200} placeholder="main" onChange={(e) => setBranch(e.target.value)} />
        </label>
        <label>Chế độ push
          <select value={mode} disabled={readOnly} onChange={(e) => setMode(e.target.value as PushMode)}>
            {PUSH_MODES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
          </select>
        </label>
      </div>
      {error && <p role="alert" className="tm-error">{error}</p>}
      {readOnly ? <p className="tm-muted">Chỉ Host sửa được cấu hình này.</p> : (
        <div className="tm-meta">
          <button type="submit" className="btn primary" disabled={busy || !dirty}>{busy ? "Đang lưu…" : "Lưu Git Target"}</button>
          {!dirty && <span role="status">Đang dùng cấu hình này.</span>}
        </div>
      )}
    </form>
  );
}
