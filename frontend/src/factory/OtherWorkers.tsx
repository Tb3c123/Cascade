import { WorkerMeter } from "../chat/widgets/WorkerMeter";
import { vi } from "../shared/vi";
import { StationLivePanel } from "./StationLivePanel";
import { StopWorkerButton } from "./StopWorkerButton";
import { fx } from "./text";
import type { FactorySnapshot } from "./types";
import { inFactory, type StationWorkers } from "./workers";

/** Worker của phiên chưa gắn vào bước nào: thẻ rời đã ẩn nên phải xem được ở đây. */
export function OtherWorkers({ factory, workers }: { factory: FactorySnapshot; workers: StationWorkers }) {
  const list = Object.values(workers).filter(({ worker, at }) =>
    inFactory(factory, worker, at) && !factory.steps.some((s) => s.worker_id === worker.worker_id));
  if (!list.length) return null;
  return (
    <section className="fx-others" aria-label={fx.otherWorkers}>
      <h3>{fx.otherWorkers}</h3>
      {list.map((entry) => {
        const { worker } = entry;
        return (
          <details key={worker.worker_id} open={worker.status === "running"}>
            <summary><b>{worker.cli} · {worker.role}</b> · {vi.chat.workerStatus[worker.status]} <WorkerMeter worker={worker} /></summary>
            {worker.status === "running" && <StopWorkerButton threadId={factory.thread_id} workerId={worker.worker_id} role={worker.role} />}
            <StationLivePanel entry={entry} />
          </details>
        );
      })}
    </section>
  );
}
