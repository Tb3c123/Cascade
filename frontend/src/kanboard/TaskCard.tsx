import type { KanboardColumn, KanboardTask, LinkedKanboardThread } from "../api/types";
import { CrewChip } from "./CrewChip";
import type { CrewSummary } from "./filters";
import { ThreadChip } from "./ThreadChip";
import { kb } from "./text";

interface Props {
  task: KanboardTask;
  columns: KanboardColumn[];
  threads: LinkedKanboardThread[];
  crew?: CrewSummary;
  selected: boolean;
  disabled: boolean;
  onSelect: () => void;
  onMove: (columnId: number) => void;
}

export function TaskCard({ task, columns, threads, crew, selected, disabled, onSelect, onMove }: Props) {
  const first = threads.find((t) => t.has_active_run) ?? threads[0];
  return (
    <article className={`kbv-card${selected ? " selected" : ""}`}>
      <button type="button" className="kbv-card-open" aria-expanded={selected} onClick={onSelect}>
        <strong>#{task.id} {task.title}</strong>
        {first ? <ThreadChip thread={first} /> : <span className="kbv-muted">{kb.noThread}</span>}
        {threads.length > 1 && <span className="kbv-muted">+{threads.length - 1}</span>}
        {crew && <CrewChip crew={crew} />}
      </button>
      <select aria-label={kb.columnOf(task.id)} value={task.column_id} disabled={disabled} onChange={(e) => onMove(Number(e.target.value))}>
        {columns.map((c) => <option key={c.id} value={c.id}>{c.title}</option>)}
      </select>
    </article>
  );
}
