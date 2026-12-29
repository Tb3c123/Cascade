import { useContext, useState } from "react";
import { cloneView, configWarning } from "./cloneModel";
import { ProjectActionsContext } from "./projectActions";
import { useClone } from "./useClone";

interface Props { hostUrl: string; roomId: string; projectId?: string; url: string; branch: string; workspaceId?: string | null; workspaceName?: string }

/** Clone kho Git của phòng/Project thành Dự án cục bộ trên máy này. */
export function CloneProject({ hostUrl, roomId, projectId, url, branch, workspaceId, workspaceName }: Props) {
  const clone = useClone({ host_url: hostUrl, room_id: roomId, project_id: projectId, url, branch: branch || undefined });
  const actions = useContext(ProjectActionsContext);
  const [useLogin, setUseLogin] = useState(false);
  const { job, conflict, busy } = clone;
  const view = cloneView({ url, workspaceId: workspaceId ?? "", job, conflict: !!conflict, error: clone.error });
  const linkedId = workspaceId || job?.workspace_id || "";
  // Cảnh báo chỉ thuộc về đúng Dự án vừa clone, không theo thư mục gắn tay sau đó.
  const fresh = job?.status === "done" && job.workspace_id === linkedId ? job : undefined;
  const warning = configWarning(fresh?.agent_configs);

  if (view === "nogit") return <p className="tm-muted">Chưa có kho Git để clone.</p>;
  return (
    <div className="tm-clone" aria-live="polite">
      {view !== "linked" && <p className="tm-clone-url"><code>{url}</code> <span className="tm-muted">nhánh {branch || "mặc định"}</span></p>}
      {view === "linked" && (
        <div className="tm-panelrow">
          <span className="tm-pill trusted">Đã liên kết Dự án{workspaceName ? ` · ${workspaceName}` : ""}</span>
          {linkedId && <button type="button" className="btn tm-outline" onClick={() => actions.open(linkedId, !!fresh?.default_plan)}>Mở Dự án →</button>}
        </div>
      )}
      {view === "running" && (
        <div className="tm-clone-progress">
          <div className="tm-panelrow">
            <span role="status">{job?.status === "linking" ? "Đang liên kết thư mục…" : "Đang clone và tạo Dự án cục bộ…"}</span>
            <button type="button" className="btn ghost tm-danger" disabled={busy} onClick={() => void clone.cancel()}>Hủy</button>
          </div>
          <progress aria-label="Tiến trình clone" />
          {clone.error && <p role="alert" className="tm-error">{clone.error}</p>}
        </div>
      )}
      {view === "conflict" && (
        <div role="alert" className="tm-clone-warn">
          <p>{conflict?.message || "Máy này đã có thư mục của kho mã này."}{conflict?.dir && <> <code>{conflict.dir}</code></>}</p>
          <button type="button" className="btn primary" disabled={busy} onClick={() => void clone.start(useLogin, true)}>Liên kết thư mục có sẵn</button>
        </div>
      )}
      {view === "failed" && <p role="alert" className="tm-error">{clone.error || job?.error || "Clone không thành công."}</p>}
      {(view === "ready" || view === "failed" || view === "conflict") && (
        <>
          <label className="tm-clone-check">
            <input type="checkbox" checked={useLogin} onChange={(e) => setUseLogin(e.target.checked)} />
            Dùng đăng nhập Git của máy này (repo private HTTPS)
          </label>
          {view !== "conflict" && (
            <button type="button" className="btn primary" disabled={busy} onClick={() => void clone.start(useLogin)}>
              {view === "failed" ? "Thử lại" : "Clone & tạo Dự án cục bộ"}
            </button>
          )}
        </>
      )}
      {view === "linked" && warning && <p role="status" className="tm-clone-warn">{warning}</p>}
    </div>
  );
}
