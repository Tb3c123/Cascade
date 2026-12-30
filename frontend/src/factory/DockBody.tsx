import { useState } from "react";
import { formatClock } from "../shared/observability";
import { useClock } from "../shared/useClock";
import { FactorySvg } from "./FactorySvg";
import { activeWorkers, autoStage, elapsed, isFinished, openDefects, roundDefects, rounds, stageSummary } from "./model";
import { OtherWorkers } from "./OtherWorkers";
import { PlanMilestones } from "./PlanMilestones";
import { StationInspector } from "./StationInspector";
import { fx } from "./text";
import type { FactorySnapshot, FactoryStage, LiveSteps } from "./types";
import type { StationWorkers } from "./workers";
import "./factoryInspector.css";

function Kpis({ factory }: { factory: FactorySnapshot }) {
  const now = useClock(!isFinished(factory));
  const open = openDefects(factory);
  const cells: [string, string | number, string][] = [
    [fx.time, formatClock(elapsed(factory, now)), ""],
    [fx.qcRound, `${factory.round}/${factory.max_rounds}`, "blue"],
    [fx.workers, activeWorkers(factory), "ok"],
    [fx.openDefects, open, open ? "warn" : ""],
  ];
  return <dl className="fx-kpis">{cells.map(([label, value, tone]) =>
    <div key={label}><dt>{label}</dt><dd data-tone={tone}>{value}</dd></div>)}</dl>;
}

export function DockBody({ factory, liveSteps, workers }: { factory: FactorySnapshot; liveSteps: LiveSteps; workers: StationWorkers }) {
  const [picked, setPicked] = useState<number | null>(null);
  // `undefined` = tự theo trạm đang chạy; `null` = người dùng đã đóng.
  const [selected, setSelected] = useState<FactoryStage | null | undefined>(undefined);
  const list = rounds(factory);
  const current = picked ?? (factory.round || list.at(-1)?.round || 0);
  // Vòng mới chưa có kết quả thì mũi tên vẫn kể lỗi đã trả từ vòng trước.
  const returned = roundDefects(factory, current) || roundDefects(factory, current - 1);
  const shown = selected === undefined ? autoStage(factory, current) : selected;
  return (
    <div className="fx-body">
      {factory.plan && <PlanMilestones plan={factory.plan} />}
      <div className="fx-board">
        <FactorySvg stages={stageSummary(factory, current)} returned={returned} selected={shown}
          onSelect={(stage) => setSelected(stage === shown ? null : stage)} />
        {list.length > 0 && (
          <fieldset className="fx-rounds">
            <legend className="sr-only">{fx.rounds}</legend>
            {list.map((r) => (
              <button key={r.round} type="button" aria-pressed={r.round === current} data-state={r.state}
                onClick={() => setPicked(r.round)}>{fx.roundTab(r)}</button>
            ))}
          </fieldset>
        )}
      </div>
      <Kpis factory={factory} />
      {shown && <StationInspector factory={factory} stage={shown} round={current} liveSteps={liveSteps} workers={workers}
        onClose={() => setSelected(null)} />}
      <OtherWorkers factory={factory} workers={workers} />
    </div>
  );
}
