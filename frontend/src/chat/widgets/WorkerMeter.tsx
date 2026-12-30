import type { WorkerRunEntry } from "../../api/types";
import { elapsedSecs, formatClock, isStalled } from "../../shared/observability";
import { useClock } from "../../shared/useClock";
import { viLive } from "../../shared/vi.live";

/** Đồng hồ, nhãn xếp hàng và bước đang chạy trên đầu thẻ worker. */
export function WorkerMeter({ worker }: { worker: WorkerRunEntry }) {
  const running = worker.status === "running";
  const now = useClock(running);
  const stalled = running && isStalled(worker, now);
  const end = running ? now : worker.ended_at;
  return (
    <>
      {running && worker.queued === true && <span className="worker-queued">{viLive.queued}</span>}
      {worker.started_at && end && !(running && worker.queued) ? (
        <span className={`worker-clock num${stalled ? " stalled" : ""}`} title={stalled ? viLive.stalled : undefined}>
          {formatClock(elapsedSecs(worker.started_at, end))}{stalled && " ⚠"}
        </span>
      ) : null}
      {running && worker.step && <span className="worker-step" title={worker.step}>{worker.step}</span>}
    </>
  );
}
