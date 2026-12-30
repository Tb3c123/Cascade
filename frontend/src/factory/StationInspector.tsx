import { stageSteps } from "./model";
import { StationStep } from "./StationStep";
import { fx } from "./text";
import type { FactorySnapshot, FactoryStage, LiveSteps } from "./types";
import type { StationWorkers } from "./workers";

interface Props { factory: FactorySnapshot; stage: FactoryStage; round: number; liveSteps: LiveSteps; workers: StationWorkers; onClose: () => void }

export function StationInspector({ factory, stage, round, liveSteps, workers, onClose }: Props) {
  const steps = stageSteps(factory, stage, round);
  return (
    <section className="fx-inspector" aria-label={fx.inspector(stage)}>
      <header>
        <h3>{fx.inspector(stage)}</h3>
        <button type="button" className="fx-btn" aria-label={fx.close} onClick={onClose}>×</button>
      </header>
      {steps.length === 0 ? <p className="fx-note">{fx.noSteps}</p> : (
        <ul>{steps.map((s) => <StationStep key={s.id} step={s} threadId={factory.thread_id}
          live={s.worker_id ? liveSteps[s.worker_id] : undefined}
          entry={s.worker_id ? workers[s.worker_id] : undefined} />)}</ul>
      )}
    </section>
  );
}
