import { useCallback, useEffect, useState } from "react";
import {
  type ScheduleDraft, type ScheduleItem, type ScheduleRun, type WorkspaceInfo,
  createSchedule, deleteSchedule, listScheduleRuns, listSchedules, listWorkspaces, runScheduleNow, updateSchedule,
} from "../../api";
import { listRooms } from "../../api/rooms";
import { ScheduleForm } from "./ScheduleForm";
import "./schedules.css";

const fmtVn = (ts: number | null) =>
  ts ? new Date(ts * 1000).toLocaleString("vi-VN", { timeZone: "Asia/Ho_Chi_Minh", hour12: false }) : "—";

/** Tab Quản trị: quản lý lịch chạy định kỳ / hẹn giờ cho cả 3 CLI (agy, claude, codex). */
export function SchedulesPage({ onOpenThread }: { onOpenThread?: (threadId: string) => void }) {
  const [items, setItems] = useState<ScheduleItem[] | null>(null);
  const [workspaces, setWorkspaces] = useState<WorkspaceInfo[]>([]);
  const [roomNames, setRoomNames] = useState<Record<string, string>>({});
  const [editing, setEditing] = useState<ScheduleItem | "new" | null>(null);
  const [runsById, setRunsById] = useState<Record<string, ScheduleRun[]>>({});
  const [openRuns, setOpenRuns] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const [note, setNote] = useState("");

  const run = useCallback(async (task: () => Promise<void>, fallback: string) => {
    setBusy(true); setErr(""); setNote("");
    try { await task(); } catch (e) { setErr(e instanceof Error ? e.message : fallback); } finally { setBusy(false); }
  }, []);

  const load = useCallback(() => run(async () => {
    const [list, ws] = await Promise.all([listSchedules(), listWorkspaces().catch(() => [])]);
    setItems(list); setWorkspaces(ws);
  }, "Không tải được danh sách lịch chạy."), [run]);

  useEffect(() => { void load(); }, [load]);
  useEffect(() => {
    listRooms().then((r) => setRoomNames(Object.fromEntries(r.hosted.map((x) => [x.id, x.name])))).catch(() => {});
  }, []);

  const onSave = (draft: ScheduleDraft) => run(async () => {
    if (editing && editing !== "new") {
      const updated = await updateSchedule(editing.id, draft);
      setItems((prev) => prev?.map((x) => (x.id === updated.id ? updated : x)) ?? [updated]);
    } else {
      const created = await createSchedule(draft);
      setItems((prev) => [created, ...(prev ?? [])]);
    }
    setEditing(null);
  }, "Không lưu được lịch chạy.");

  const onToggle = (it: ScheduleItem) => run(async () => {
    const updated = await updateSchedule(it.id, { enabled: !it.enabled });
    setItems((prev) => prev?.map((x) => (x.id === updated.id ? updated : x)) ?? null);
  }, "Không đổi được trạng thái lịch.");

  const onDelete = (it: ScheduleItem) => {
    if (!window.confirm(`Xóa lịch "${it.title}"?`)) return;
    void run(async () => {
      await deleteSchedule(it.id);
      setItems((prev) => prev?.filter((x) => x.id !== it.id) ?? null);
    }, "Không xóa được lịch chạy.");
  };

  const onRunNow = (it: ScheduleItem) => run(async () => {
    const res = await runScheduleNow(it.id);
    setNote(res.thread_id ? `Đã kích hoạt "${it.title}" (Thread ${res.thread_id}).` : `Đã kích hoạt "${it.title}".`);
    setItems(await listSchedules());
  }, "Không kích hoạt được lịch chạy.");

  const toggleRuns = (id: string) => {
    if (openRuns === id) return setOpenRuns(null);
    setOpenRuns(id);
    void listScheduleRuns(id).then((rows) => setRunsById((p) => ({ ...p, [id]: rows }))).catch(() => {});
  };

  return (
    <div className="sch-page">
      <div className="sch-bar">
        <button type="button" className="btn primary" disabled={busy} onClick={() => setEditing("new")}>+ Tạo lịch chạy</button>
        <div className="spacer" />
        <button type="button" className="btn outline" disabled={busy} onClick={() => void load()}>Làm mới</button>
      </div>
      {err && <p className="err" role="alert">{err}</p>}
      {note && <p className="empty" style={{ color: "var(--accent, #2B7DE9)" }}>{note}</p>}
      {editing && (
        <ScheduleForm initial={editing === "new" ? null : editing} workspaces={workspaces} busy={busy} onCancel={() => setEditing(null)} onSave={onSave} />
      )}
      {items === null && busy && <p className="empty">Đang tải…</p>}
      {items?.length === 0 && !editing && <p className="empty">Chưa có lịch chạy nào. Bạn có thể tạo tại đây hoặc nhắn trực tiếp cho Agent đặt lịch trong chat.</p>}
      <ul className="sch-list">
        {(items ?? []).map((it) => (
          <li key={it.id} className="sch-row">
            <div className="sch-top">
              <div className="sch-info">
                <b>{it.title}</b>
                <span className="sch-badges">
                  <span className={`sch-badge ${it.enabled ? "ok" : ""}`}>{it.enabled ? "Đang bật" : "Tạm dừng"}</span>
                  <span className="sch-badge pri">{it.cli} · {it.tier}</span>
                  {it.room_id && <span className="sch-badge pri">Tạo Issue · {roomNames[it.room_id] ?? "Teams Room"}</span>}
                  {it.fail_streak >= 3 && <span className="sch-badge err">Tự dừng (3 lỗi)</span>}
                </span>
                <div className="sch-meta">
                  {it.cron_expr ? <>Cron: <code>{it.cron_expr}</code></> : <>Chạy 1 lần: {fmtVn(it.run_once_at)}</>}
                  {" · "}Kế tiếp: {fmtVn(it.next_run_at)} · Đã chạy: {it.run_count} lần
                  {it.workspace_id && <> · WS: <code>{it.workspace_id}</code></>}
                </div>
              </div>
              <div className="sch-actions">
                <button type="button" className="btn outline pri" disabled={busy} onClick={() => void onRunNow(it)}>Chạy ngay</button>
                <button type="button" className="btn outline" disabled={busy} onClick={() => void onToggle(it)}>{it.enabled ? "Tắt" : "Bật"}</button>
                <button type="button" className="btn outline" disabled={busy} onClick={() => toggleRuns(it.id)}>Lịch sử</button>
                <button type="button" className="btn outline" disabled={busy} onClick={() => setEditing(it)}>Sửa</button>
                <button type="button" className="btn outline danger" disabled={busy} onClick={() => onDelete(it)}>Xóa</button>
              </div>
            </div>
            {openRuns === it.id && (
              <div className="sch-runs">
                {(runsById[it.id] ?? []).length === 0 ? <span>Chưa có lượt chạy nào.</span> : (runsById[it.id] ?? []).map((r) => (
                  <div key={r.id} className="sch-run">
                    <span><b>{r.status}</b> · {fmtVn(r.started_at)}{r.summary ? ` · ${r.summary}` : ""}{r.error ? ` — ${r.error}` : ""}</span>
                    {r.thread_id && onOpenThread && <button type="button" className="btn sm ghost" onClick={() => onOpenThread(r.thread_id!)}>Mở Thread</button>}
                  </div>
                ))}
              </div>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}
