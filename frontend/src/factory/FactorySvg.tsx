import { Fragment } from "react";
import { elapsedSecs, formatClock } from "../shared/observability";
import { useClock } from "../shared/useClock";
import { edgeStates, type stageSummary } from "./model";
import { fx } from "./text";
import type { FactoryStage } from "./types";
import "./factoryStations.css";

interface Props { stages: ReturnType<typeof stageSummary>; returned: number; selected: FactoryStage | null; onSelect: (stage: FactoryStage) => void }

function Since({ at }: { at: number }) {
  const now = useClock(true);
  return <span className="fx-since">{formatClock(elapsedSecs(at, now))}</span>;
}

/** Bốn trạm là nút thật; đường nối và mũi tên trả lỗi là SVG. */
export function FactorySvg({ stages, returned, selected, onSelect }: Props) {
  const edges = edgeStates(stages.map((s) => s.status));
  return (
    <fieldset className="fx-line">
      <legend className="sr-only">{fx.stations}</legend>
      {stages.map(({ stage, status, since }, i) => (
        <Fragment key={stage}>
          {i > 0 && (
            <span className={`fx-edge e${i}`} data-state={edges[i - 1]} aria-hidden="true">
              <svg viewBox="0 0 32 10" preserveAspectRatio="none"><path className="fx-pipe" d="M0 5H25" /><path className="fx-tip" d="M24 1l8 4-8 4z" /></svg>
              {i === 2 && <b>⇄</b>}
            </span>
          )}
          <button type="button" className={`fx-station s-${stage}`} data-status={status} aria-pressed={selected === stage}
            aria-label={`${i + 1}. ${fx.stage[stage]}: ${fx.status[status]}`} onClick={() => onSelect(stage)}>
            <span className="fx-name"><i>{i + 1}. </i>{fx.stage[stage]}</span>
            <span className="fx-mark" aria-hidden="true">{fx.icon[status]}</span>
            {since !== null && <Since at={since} />}
          </button>
        </Fragment>
      ))}
      {returned > 0 && (
        <div className="fx-return">
          <svg viewBox="0 0 100 20" preserveAspectRatio="none" aria-hidden="true"><path d="M75 0C75 20 25 20 25 4" /></svg>
          <span className="fx-arrow" aria-hidden="true" />
          <p>{fx.returned(returned)}</p>
        </div>
      )}
    </fieldset>
  );
}
