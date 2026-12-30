import { WorkerMeter } from "../chat/widgets/WorkerMeter";
import { elapsedSecs, formatClock } from "../shared/observability";
import { useClock } from "../shared/useClock";
import { StationLivePanel } from "./StationLivePanel";
import { StepEvidenceBlock } from "./StepEvidence";
import { StopWorkerButton } from "./StopWorkerButton";
import { fx } from "./text";
import type { FactoryStep, LiveSteps } from "./types";
import type { StationWorker } from "./workers";

interface Props { step: FactoryStep; threadId: string; live?: LiveSteps[string]; entry?: StationWorker }

export function StationStep({ step, threadId, live, entry }: Props) {
  const running = step.status === "running";
  const now = useClock(running);
  const end = step.ended_at ?? (running ? now : step.started_at);
  return (
    <li className="fx-step">
      <div className="fx-step-head">
        <p><b>{step.cli} · {step.role}</b> · {fx.permission(step.permission)}{entry?.worker.model ? ` · ${entry.worker.model}` : ""}</p>
        <span data-status={step.status}>{fx.icon[step.status]} {fx.status[step.status]}{entry?.worker.started_at ? "" : ` · ${formatClock(elapsedSecs(step.started_at, end))}`}</span>
        {entry && <WorkerMeter worker={entry.worker} />}
        {running && step.worker_id && <StopWorkerButton threadId={threadId} workerId={step.worker_id} role={step.role} />}
      </div>
      {running && !entry && (
        <p className="fx-tool">{fx.step}: <code>{live?.step || fx.starting}</code>
          {live?.step_started_at ? ` (${formatClock(elapsedSecs(live.step_started_at, now))})` : ""}</p>
      )}
      {step.summary && <p className="fx-note">{step.summary}</p>}
      {entry && <StationLivePanel entry={entry} />}
      {step.has_evidence && <StepEvidenceBlock threadId={threadId} step={step} />}
    </li>
  );
}
