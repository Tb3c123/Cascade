import { useCallback, useState } from "react";
import { createKanboardTask, updateKanboardTask } from "../api/integrations/kanboard";
import type { WorkspaceInfo } from "../api/types";
import { IconPlus, IconRefresh } from "../shared/icons";
import type { RunTaskInput } from "../useKanboardRunner";
import { BoardToolbar } from "./BoardToolbar";
import { type BoardFilter, filterTasks, isClosedColumn, limitColumn } from "./filters";
import { NewTaskForm } from "./NewTaskForm";
import { TaskCard } from "./TaskCard";
import { TaskDetailPanel } from "./TaskDetailPanel";
import { kb } from "./text";
import { useBoard } from "./useBoard";

interface Props {
  workspaces: WorkspaceInfo[];
  wsId: string | null;
  taskId: number | null;
  starting: boolean;
  onSelectWorkspace: (id: string) => void;
  onSelectTask: (id: number | null) => void;
  onOpenThread: (id: string) => void;
  onRun: (input: RunTaskInput) => void;
  onOpenSettings: () => void;
}

export function KanboardView(p: Props) {
  const options = p.workspaces.filter((w) => (w.kanboard_project_id ?? 0) > 0);
  const ws = options.find((w) => w.id === p.wsId) ?? options[0];
  const picker = ws && (
    <select aria-label={kb.project} value={ws.id} onChange={(e) => { p.onSelectTask(null); p.onSelectWorkspace(e.target.value); }}>
      {options.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
    </select>
  );
  return (
    <section className="kbv" aria-label={kb.title}>
      {ws ? <Board key={ws.id} {...p} workspace={ws} picker={picker} /> : <p role="status" className="kbv-empty">{kb.noProject}</p>}
    </section>
  );
}

function Board(p: Props & { workspace: WorkspaceInfo; picker: React.ReactNode }) {
  const projectId = p.workspace.kanboard_project_id ?? 0;
  const { board, error, busy, run, refresh } = useBoard(projectId);
  const [adding, setAdding] = useState(false);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<BoardFilter>("all");
  const [expanded, setExpanded] = useState<number[]>([]);
  const { onSelectTask } = p;
  const close = useCallback(() => onSelectTask(null), [onSelectTask]);
  const columns = [...(board?.columns ?? [])].sort((a, b) => a.position - b.position);
  const threadsOf = (id: number) => board?.linked_threads?.[String(id)] ?? [];
  const factoryOf = (id: number) => board?.factory_summaries?.[String(id)];
  const visible = filterTasks(board?.tasks ?? [], query, filter, board?.factory_summaries);
  return <>
    <header className="kbv-head">
      <h1>{kb.title}</h1>
      {p.picker}
      <button type="button" className="btn ghost kbv-end" aria-busy={busy === "reload"} onClick={() => void run("reload", refresh)}><IconRefresh />{kb.refresh}</button>
      <button type="button" className="btn primary" aria-expanded={adding} disabled={!columns.length} onClick={() => setAdding((v) => !v)}><IconPlus />{kb.newCard}</button>
    </header>
    {error && <p role="alert" className="kbv-empty">{error}</p>}
    {!board && !error && <p role="status" className="kbv-empty">{kb.loading}</p>}
    {board && !board.configured && <div className="kbv-empty"><p>{kb.notConfigured}</p><button type="button" className="btn" onClick={p.onOpenSettings}>{kb.openSettings}</button></div>}
    {adding && board?.configured && <NewTaskForm columns={columns} busy={busy === "create"} onCreate={(input, done) => void run("create", async () => {
      await createKanboardTask({ project_id: projectId, ...input });
      done();
      setAdding(false);
      await refresh();
    })} />}
    {board?.configured && <BoardToolbar query={query} filter={filter} onQuery={setQuery} onFilter={setFilter} />}
    <div className="kbv-body">
      <div className="kbv-cols">
        {columns.map((column) => {
          const tasks = visible.filter((t) => t.column_id === column.id);
          const { shown, hidden } = limitColumn(tasks, isClosedColumn(column.title), expanded.includes(column.id));
          return (
            <section key={column.id} className="kbv-col" aria-label={column.title}>
              <h2><span>{column.title}</span><span>{tasks.length}</span></h2>
              {tasks.length === 0 && <p className="kbv-muted">{query || filter !== "all" ? kb.noMatch : kb.emptyColumn}</p>}
              {shown.map((t) => (
                <TaskCard key={t.id} task={t} factory={factoryOf(t.id)} columns={columns} threads={threadsOf(t.id)} selected={p.taskId === t.id} disabled={!!busy}
                  onSelect={() => p.onSelectTask(p.taskId === t.id ? null : t.id)}
                  onMove={(columnId) => void run(`move-${t.id}`, () => updateKanboardTask(t.id, { project_id: projectId, column_id: columnId }).then(refresh))} />
              ))}
              {hidden > 0 && <button type="button" className="btn ghost kbv-more" onClick={() => setExpanded((ids) => [...ids, column.id])}>{kb.more(hidden)}</button>}
            </section>
          );
        })}
      </div>
      {p.taskId !== null && board?.configured && (
        <TaskDetailPanel key={p.taskId} taskId={p.taskId} task={board.tasks.find((t) => t.id === p.taskId)} threads={threadsOf(p.taskId)} factory={factoryOf(p.taskId)}
          starting={p.starting} onClose={close} onOpenThread={p.onOpenThread}
          onRun={(task, cli, mode) => p.onRun({ task, cli, mode, projectId, workspaceId: p.workspace.id })} />
      )}
    </div>
  </>;
}
