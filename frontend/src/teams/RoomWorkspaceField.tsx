import { useContext } from "react";
import type { WorkspaceInfo } from "../api/types";
import { CloneProject } from "./CloneProject";
import type { RoomEntry } from "./TeamsView";
import { setRoomWorkspace } from "./cloneApi";
import { ProjectActionsContext } from "./projectActions";
import { useAction } from "./useAction";
import { cloneKey, forgetClone } from "./useClone";

interface Props { room: RoomEntry; url: string; branch: string; workspaces: WorkspaceInfo[] }

/** Dự án cục bộ của Git mặc định: clone mới, hoặc liên kết thư mục có sẵn. */
export function RoomWorkspaceField({ room, url, branch, workspaces }: Props) {
  const actions = useContext(ProjectActionsContext);
  const { busy, error, run } = useAction();
  const current = room.localWorkspaceId ?? "";
  const pick = (id: string) => void run(async () => {
    await setRoomWorkspace(room.hostUrl, room.roomId, id || null);
    forgetClone(cloneKey(room.hostUrl, room.roomId));
    actions.linked();
  });
  return (
    <>
      <CloneProject hostUrl={room.hostUrl} roomId={room.roomId} url={url} branch={branch} workspaceId={current} workspaceName={workspaces.find((w) => w.id === current)?.name} />
      <label className="tm-field">
        <span>Liên kết thư mục có sẵn trên máy này</span>
        <select value={current} disabled={busy} onChange={(e) => pick(e.target.value)}>
          <option value="">Chưa gắn thư mục cục bộ</option>
          {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
        </select>
      </label>
      {error && <p role="alert" className="tm-error">{error}</p>}
    </>
  );
}
