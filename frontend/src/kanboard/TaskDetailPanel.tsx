import { useEffect, useState } from "react";
import type { CliPref, ExecutionMode, KanboardTask, LinkedKanboardThread } from "../api/types";
import { IconX } from "../shared/icons";
import { CrewChip } from "./CrewChip";
import type { CrewSummary } from "./filters";
import { TaskComments } from "./TaskComments";
import { ThreadChip } from "./ThreadChip";
import { kb } from "./text";

const CLIS: CliPref[] = ["auto", "claude", "agy", "codex"];
const MODES: ExecutionMode[] = ["auto", "edit", "plan", "turbo"];

interface Props {
  taskId: number;
  task?: KanboardTask;
  threads: LinkedKanboardThread[];
  crew?: CrewSummary;
  starting: boolean;
  onClose: () => void;
  onOpenThread: (id: string) => void;
  onRun: (task: KanboardTask, cli: CliPref, mode: ExecutionMode, crew?: boolean) => void;
}

export function TaskDetailPanel({ taskId, task, threads, crew, starting, onClose, onOpenThread, onRun }: Props) {
  const [cli, setCli] = useState<CliPref>("auto");
  const [mode, setMode] = useState<ExecutionMode>("auto");
  useEffect(() => {
    const esc = (e: KeyboardEvent) => { if (e.key === "Escape") onClose(); };
    window.addEventListener("keydown", esc);
    return () => window.removeEventListener("keydown", esc);
  }, [onClose]);
  return (
    <aside className="kbv-panel" aria-label={kb.detail(taskId)}>
      <div className="kbv-row">
        <span className="kbv-muted">{kb.detail(taskId)}</span>
        <button type="button" className="btn icon ghost kbv-end" aria-label={kb.close} onClick={onClose}><IconX /></button>
      </div>
      {task ? <>
        <h2>{task.title}</h2>
        {crew && <div><CrewChip crew={crew} /></div>}
        <p className="kbv-desc">{task.description || kb.noDesc}</p>
      </> : <p className="kbv-muted">{kb.missing}</p>}
      <section className="kbv-sec">
        <h3>{kb.threads}</h3>
        {threads.length === 0 && <p className="kbv-muted">{kb.noThread}</p>}
        {threads.map((t) => (
          <div key={t.id} className="kbv-thread">
            <ThreadChip thread={t} />
            <button type="button" className="btn ghost" onClick={() => onOpenThread(t.id)}>{kb.openInChat}</button>
          </div>
        ))}
      </section>
      {task && <section className="kbv-sec">
        <h3>{kb.run}</h3>
        <div className="kbv-row">
          <label>CLI <select value={cli} onChange={(e) => setCli(e.target.value as CliPref)}>{CLIS.map((c) => <option key={c} value={c}>{c}</option>)}</select></label>
          <label>{kb.mode} <select value={mode} onChange={(e) => setMode(e.target.value as ExecutionMode)}>{MODES.map((m) => <option key={m} value={m}>{m}</option>)}</select></label>
        </div>
        {mode === "turbo" && <p className="kbv-warn" role="status">{kb.turboWarn}</p>}
        <div className="kbv-row">
          <button type="button" className="btn primary" aria-busy={starting} disabled={starting} onClick={() => onRun(task, cli, mode)}>{starting ? kb.starting : kb.runBtn}</button>
          <button type="button" className="btn kbv-runcrew" disabled={starting} onClick={() => onRun(task, cli, mode, true)}>{kb.runCrew}</button>
        </div>
      </section>}
      {task && <TaskComments key={taskId} taskId={taskId} />}
    </aside>
  );
}
