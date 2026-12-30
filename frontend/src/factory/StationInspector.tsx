import { useState } from "react";
import { stopWorker } from "../api/threads";
import { elapsedSecs, formatClock } from "../shared/observability";
import { useClock } from "../shared/useClock";
import { viLive } from "../shared/vi.live";
import { stageSteps } from "./model";
import { StepEvidenceBlock } from "./StepEvidence";
import { fx } from "./text";
import type { FactorySnapshot, FactoryStage, FactoryStep, LiveSteps } from "./types";

function StepCard({ step, threadId, live }: { step: FactoryStep; threadId: string; live?: LiveSteps[string] }) {
  const running = step.status === "running";
  const now = useClock(running);
  const [stop, setStop] = useState<"idle" | "stopping" | "failed">("idle");
  const end = step.ended_at ?? (running ? now : step.started_at);
  const onStop = (workerId: string) => {
    setStop("stopping");
    void stopWorker(threadId, workerId).catch(() => setStop("failed"));
  };
  return (
    <li className="fx-step">
      <div className="fx-step-head">
        <p><b>{step.role}</b> · {step.cli} · {fx.permission(step.permission)}</p>
        <span data-status={step.status}>{fx.icon[step.status]} {fx.status[step.status]} · {formatClock(elapsedSecs(step.started_at, end))}</span>
        {running && step.worker_id && (
          <button type="button" className="fx-btn fx-danger" disabled={stop === "stopping"} aria-label={viLive.stopWorker(step.role)}
            onClick={() => step.worker_id && onStop(step.worker_id)}>{stop === "stopping" ? fx.stopping : `■ ${fx.stopOne}`}</button>
        )}
      </div>
      {stop === "failed" && <p className="fx-error" role="alert">{viLive.stopFailed}</p>}
      {running && (
        <p className="fx-tool">{fx.step}: <code>{live?.step || fx.starting}</code>
          {live?.step_started_at ? ` (${formatClock(elapsedSecs(live.step_started_at, now))})` : ""}</p>
      )}
      {step.summary && <p className="fx-note">{step.summary}</p>}
      {step.has_evidence && <StepEvidenceBlock threadId={threadId} step={step} />}
    </li>
  );
}

interface Props { factory: FactorySnapshot; stage: FactoryStage; round: number; liveSteps: LiveSteps; onClose: () => void }

export function StationInspector({ factory, stage, round, liveSteps, onClose }: Props) {
  const steps = stageSteps(factory, stage, round);
  return (
    <section className="fx-inspector" aria-label={fx.inspector(stage)}>
      <header>
        <h3>{fx.inspector(stage)}</h3>
        <button type="button" className="fx-btn" aria-label={fx.close} onClick={onClose}>×</button>
      </header>
      {steps.length === 0 ? <p className="fx-note">{fx.noSteps}</p> : (
        <ul>{steps.map((s) => <StepCard key={s.id} step={s} threadId={factory.thread_id}
          live={s.worker_id ? liveSteps[s.worker_id] : undefined} />)}</ul>
      )}
    </section>
  );
}
