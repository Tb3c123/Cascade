import { useContext, useState } from "react";
import { stopWorker } from "../../api/threads";
import { viLive } from "../../shared/vi.live";
import { LiveContext } from "../liveContext";

/** Dừng riêng một worker. Giữ trạng thái "đang dừng" tới khi máy chủ báo xong để không bấm đúp. */
export function WorkerStop({ workerId, role }: { workerId: string; role: string }) {
  const { threadId } = useContext(LiveContext);
  const [state, setState] = useState<"idle" | "stopping" | "failed">("idle");
  if (!threadId) return null;
  const stop = () => {
    setState("stopping");
    void stopWorker(threadId, workerId).catch(() => setState("failed"));
  };
  return (
    <div className="worker-actions">
      {state === "failed" && <span role="alert">{viLive.stopFailed}</span>}
      <button type="button" className="worker-stop" disabled={state === "stopping"}
        aria-label={viLive.stopWorker(role)} onClick={stop}>
        {state === "stopping" ? viLive.stopping : `■ ${viLive.stop}`}
      </button>
    </div>
  );
}
