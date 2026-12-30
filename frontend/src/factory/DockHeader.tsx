import { formatClock } from "../shared/observability";
import { useClock } from "../shared/useClock";
import { activeWorkers, elapsed, isFinished, rounds, totalDefects } from "./model";
import { fx } from "./text";
import type { FactorySnapshot } from "./types";

interface Props { factory: FactorySnapshot; open: boolean; stopping: boolean; onToggle: () => void; onStop: () => void; onHide: () => void }

export function DockHeader({ factory, open, stopping, onToggle, onStop, onHide }: Props) {
  const finished = isFinished(factory);
  const now = useClock(!finished);
  const workers = activeWorkers(factory);
  const defects = totalDefects(factory);
  return (
    <div className="fx-head">
      <span className="fx-led" data-status={factory.status} aria-hidden="true" />
      <p className="fx-summary" title={factory.stop_reason ? `${factory.title} — ${factory.stop_reason}` : factory.title}>
        <span>{fx.headline(factory, rounds(factory))}</span>
        {!finished && workers > 0 && <span className="fx-extra"> · {workers} worker</span>}
        {defects > 0 && <span className="fx-extra"> · {defects} lỗi trả về</span>}
        <span> · {formatClock(elapsed(factory, now))}</span>
      </p>
      {/* Giữ focus ô nhập để Dock không nhảy giữa lúc bấm. */}
      <button type="button" className="fx-btn fx-toggle" aria-expanded={open} aria-label={open ? fx.collapse : fx.expand} onPointerDown={(e) => e.preventDefault()} onClick={onToggle}>
        <span className="fx-label">{open ? fx.collapse : finished ? fx.history : fx.expand}</span>
        <span aria-hidden="true">{open ? "⌃" : "⌄"}</span>
      </button>
      {factory.status === "active" && (
        <button type="button" className="fx-btn fx-danger fx-stop" disabled={stopping} aria-label={fx.stopAll} onClick={onStop}>
          {stopping ? fx.stopping : `■ ${fx.stop}`}
        </button>
      )}
      {finished && <button type="button" className="fx-btn fx-hide" aria-label={fx.hide} title={fx.hide} onClick={onHide}>×</button>}
    </div>
  );
}
