import { useState } from "react";
import { stopWorker } from "../api/threads";
import { viLive } from "../shared/vi.live";
import { fx } from "./text";

/** Dừng riêng một worker; giữ trạng thái "đang dừng" để không bấm đúp. */
export function StopWorkerButton({ threadId, workerId, role }: { threadId: string; workerId: string; role: string }) {
  const [state, setState] = useState<"idle" | "stopping" | "failed">("idle");
  const stop = () => {
    setState("stopping");
    void stopWorker(threadId, workerId).catch(() => setState("failed"));
  };
  return (
    <>
      {state === "failed" && <span className="fx-error" role="alert">{viLive.stopFailed}</span>}
      <button type="button" className="fx-btn fx-danger" disabled={state === "stopping"}
        aria-label={viLive.stopWorker(role)} onClick={stop}>{state === "stopping" ? fx.stopping : `■ ${fx.stopOne}`}</button>
    </>
  );
}
