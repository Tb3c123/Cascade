import { useCallback, useEffect, useMemo, useState } from "react";
import { type ScheduleItem, type WorkspaceInfo, createSchedule, listSchedules, runScheduleNow } from "../../api";
import { ScheduleForm } from "./ScheduleForm";
import "./schedules.css";

interface Props {
  workspaceId?: string | null;
  workspaces: WorkspaceInfo[];
  onExpand: () => void;
  onOpenThread?: (id: string) => void;
}

export function SchedulesPane({ workspaceId, workspaces, onExpand, onOpenThread }: Props) {
  const [items, setItems] = useState<ScheduleItem[]>([]);
  const [creating, setCreating] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [note, setNote] = useState("");
  const load = useCallback(() => listSchedules().then(setItems).catch(() => setError("Không tải được kế hoạch.")), []);
  useEffect(() => { void load(); }, [load]);
  const ordered = useMemo(() => [...items].sort((a, b) => Number(b.workspace_id === workspaceId) - Number(a.workspace_id === workspaceId)), [items, workspaceId]);
  const save = async (draft: Parameters<typeof createSchedule>[0]) => {
    setBusy(true); setError("");
    try { const created = await createSchedule(draft); setItems((prev) => [created, ...prev]); setCreating(false); }
    catch { setError("Không lưu được kế hoạch."); }
    finally { setBusy(false); }
  };
  const runNow = async (item: ScheduleItem) => {
    setBusy(true); setError(""); setNote("");
    try { const result = await runScheduleNow(item.id); setNote(`Đã chạy “${item.title}”.`); if (result.thread_id) setItems((prev) => prev.map((x) => x.id === item.id ? { ...x, last_thread_id: result.thread_id ?? null } : x)); }
    catch { setError("Không chạy được kế hoạch."); }
    finally { setBusy(false); }
  };
  return <section className="sch-pane" aria-label="Lên kế hoạch">
    <header><b>Lên kế hoạch</b><div><button type="button" className="btn sm ghost" onClick={onExpand}>Mở rộng ↗</button><button type="button" className="btn sm primary" disabled={busy} onClick={() => setCreating((v) => !v)}>+ Tạo nhanh</button></div></header>
    {error && <p className="err" role="alert">{error}</p>}{note && <p className="sch-note">{note}</p>}
    {creating && <ScheduleForm initial={null} workspaces={workspaces} busy={busy} onCancel={() => setCreating(false)} onSave={save} />}
    {!creating && ordered.length === 0 && <p className="empty">Chưa có kế hoạch nào.</p>}
    <ul>{ordered.slice(0, 12).map((item) => <li key={item.id}>
      <div><b>{item.title}</b><small>{item.workspace_id === workspaceId ? "Workspace hiện tại" : item.workspace_id ? "Workspace khác" : "Tự do"} · {item.cron_expr ?? "Chạy một lần"}</small></div>
      <div className="sch-pane-actions"><button type="button" className="btn sm outline pri" disabled={busy || !item.enabled} onClick={() => void runNow(item)}>Chạy ngay</button>
        <button type="button" className="btn sm ghost" disabled={!item.last_thread_id && !item.thread_id} onClick={() => { const id = item.last_thread_id ?? item.thread_id; if (id) onOpenThread?.(id); }}>Mở</button></div>
    </li>)}</ul>
  </section>;
}
