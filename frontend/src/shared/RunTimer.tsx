import { elapsedSecs, formatClock, isStalled, type RunInfo } from "./observability";
import { useClock } from "./useClock";
import { viLive } from "./vi.live";
import "./runTimer.css";

/** Đồng hồ của một lượt đang chạy. `detail` hiện thêm tên bước. */
export function RunTimer({ info, detail = false }: { info: RunInfo; detail?: boolean }) {
  const now = useClock(true);
  const stalled = isStalled(info, now);
  const step = info.step || (info.waiting_workers ? viLive.waiting : viLive.running);
  return (
    <span className={`run-timer${stalled ? " stalled" : ""}${detail ? " detail" : ""}`}
      title={stalled ? `${step} — ${viLive.stalled}` : step}>
      <span className="num">{formatClock(elapsedSecs(info.started_at, now))}{stalled && " ⚠"}</span>
      {detail && <span className="run-step">{step}</span>}
    </span>
  );
}
