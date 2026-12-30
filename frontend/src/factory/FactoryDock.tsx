import { memo, type MutableRefObject, useMemo, useRef } from "react";
import type { WorkerRunEntry } from "../api/types";
import { DockBody } from "./DockBody";
import { DockHeader } from "./DockHeader";
import { FactoryActions } from "./FactoryActions";
import { fx } from "./text";
import type { FactorySnapshot, LiveSteps } from "./types";
import { useDockOpen } from "./useDockOpen";
import { useFactory } from "./useFactory";
import { type ChatBridge, useFactoryAction } from "./useFactoryAction";
import type { StationWorkers } from "./workers";
import "./factory.css";

interface ViewProps { factory: FactorySnapshot; liveSteps: LiveSteps; workers: StationWorkers; chat: MutableRefObject<ChatBridge>; busy: boolean; reload: () => unknown }

/** Chỉ vẽ lại khi ảnh chụp hoặc bước công cụ đổi, không theo từng token chat. */
const DockView = memo(function DockView({ factory, liveSteps, workers, chat, busy, reload }: ViewProps) {
  const ref = useRef<HTMLElement>(null);
  const dock = useDockOpen(factory, ref);
  const actions = useFactoryAction(factory, chat, reload);
  if (dock.hidden) return null;
  return (
    <section ref={ref} className="fx-dock" aria-label={fx.dock} data-status={factory.status}>
      <DockHeader factory={factory} open={dock.open} onToggle={dock.toggle} onHide={dock.hide}
        stopping={actions.pending === "abort"} onStop={() => void actions.stop()} />
      <FactoryActions factory={factory} actions={actions} busy={busy} />
      {dock.open && <DockBody key={factory.session_id} factory={factory} liveSteps={liveSteps} workers={workers} />}
    </section>
  );
});

function useLiveSteps(workersByMsg: Record<string, WorkerRunEntry[]>) {
  const key = JSON.stringify(Object.values(workersByMsg).flat().filter((w) => w.status === "running")
    .map((w) => [w.worker_id, w.step ?? null, w.step_started_at ?? null]));
  return useMemo<LiveSteps>(() => Object.fromEntries((JSON.parse(key) as [string, string | null, number | null][])
    .map(([id, step, at]) => [id, { step, step_started_at: at }])), [key]);
}

interface Props extends ChatBridge { threadId: string | null; workersByMsg: Record<string, WorkerRunEntry[]>; stationWorkers: StationWorkers }

export function FactoryDock({ threadId, workersByMsg, stationWorkers, busy, onContinue, onStopRun }: Props) {
  const { factory, loadFailed, reload } = useFactory(threadId, busy);
  const liveSteps = useLiveSteps(workersByMsg);
  const chat = useRef<ChatBridge>({ busy, onContinue, onStopRun });
  chat.current = { busy, onContinue, onStopRun };
  if (factory) return <DockView factory={factory} liveSteps={liveSteps} workers={stationWorkers} chat={chat} busy={busy} reload={reload} />;
  if (!loadFailed) return null;
  return (
    <div className="fx-dock fx-load-error" role="alert">
      <span>{fx.loadFailed}</span>
      <button type="button" className="fx-btn" onClick={() => void reload()}>{fx.retry}</button>
    </div>
  );
}
