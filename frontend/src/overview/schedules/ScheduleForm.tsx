import { useState } from "react";
import type { CliPref, ExecutionMode, ScheduleDraft, ScheduleItem, ThreadMode, TierName, WorkspaceInfo } from "../../api";
import { ScheduleRoomFields } from "./ScheduleRoomFields";

const PRESETS: [string, string][] = [
  ["08:00 hằng ngày", "0 8 * * *"],
  ["Mỗi 6 tiếng", "0 */6 * * *"],
  ["18:00 Thứ 6", "0 18 * * 5"],
  ["Mỗi 30 phút", "*/30 * * * *"],
];

interface Props {
  initial: ScheduleItem | null;
  workspaces: WorkspaceInfo[];
  busy: boolean;
  onCancel: () => void;
  onSave: (draft: ScheduleDraft) => Promise<void>;
}

const toLocalInput = (ts: number | null) => {
  if (!ts) return "";
  const d = new Date(ts * 1000);
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
};

/** Form tạo hoặc chỉnh sửa một lịch chạy tự động (Cron UTC+7 hoặc hẹn giờ 1 lần). */
export function ScheduleForm({ initial, workspaces, busy, onCancel, onSave }: Props) {
  const [title, setTitle] = useState(initial?.title ?? "");
  const [workspaceId, setWorkspaceId] = useState(initial?.workspace_id ?? "");
  const [kind, setKind] = useState<"cron" | "once">(initial?.run_once_at && !initial?.cron_expr ? "once" : "cron");
  const [cronExpr, setCronExpr] = useState(initial?.cron_expr ?? "0 8 * * *");
  const [onceAt, setOnceAt] = useState(toLocalInput(initial?.run_once_at ?? null));
  const [cli, setCli] = useState<CliPref>(initial?.cli ?? "auto");
  const [tier, setTier] = useState<TierName>(initial?.tier ?? "balanced");
  const [mode, setMode] = useState<ExecutionMode>(initial?.execution_mode ?? "auto");
  const [threadMode, setThreadMode] = useState<ThreadMode>(initial?.thread_mode ?? "new");
  const [prompt, setPrompt] = useState(initial?.prompt ?? "");
  const [room, setRoom] = useState({ room_id: initial?.room_id ?? "", agent_id: initial?.agent_id ?? "" });
  const [localErr, setLocalErr] = useState("");

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || !prompt.trim()) return setLocalErr("Cần nhập tên lịch và nội dung prompt.");
    let runOnce: number | null = null;
    if (kind === "once") {
      const ms = Date.parse(onceAt);
      if (!Number.isFinite(ms)) return setLocalErr("Cần chọn thời điểm chạy hợp lệ.");
      runOnce = Math.floor(ms / 1000);
    } else if (cronExpr.trim().split(/\s+/).length !== 5) {
      return setLocalErr("Biểu thức cron phải gồm đúng 5 trường (phút giờ ngày tháng thứ).");
    }
    setLocalErr("");
    void onSave({
      title: title.trim(),
      workspace_id: workspaceId || null,
      thread_mode: threadMode,
      cli,
      tier,
      execution_mode: mode,
      prompt: prompt.trim(),
      ...room,
      cron_expr: kind === "cron" ? cronExpr.trim() : null,
      run_once_at: kind === "once" ? runOnce : null,
    });
  };

  return (
    <form className="sch-form" onSubmit={submit}>
      <label className="sch-field">Tên lịch<input value={title} onChange={(e) => setTitle(e.target.value)} placeholder="Vd: Kiểm tra NAS mỗi sáng" required /></label>
      <label className="sch-field">Workspace
        <select value={workspaceId} onChange={(e) => setWorkspaceId(e.target.value)}>
          <option value="">Tự do (không gắn workspace)</option>
          {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
        </select>
      </label>
      <ScheduleRoomFields roomId={room.room_id} agentId={room.agent_id} onChange={(room_id, agent_id) => setRoom({ room_id, agent_id })} />
      <label className="sch-field">Kiểu lịch
        <select value={kind} onChange={(e) => setKind(e.target.value as "cron" | "once")}>
          <option value="cron">Định kỳ (Cron 5 trường · Giờ VN)</option>
          <option value="once">Chạy 1 lần (Hẹn giờ)</option>
        </select>
      </label>
      {kind === "cron" ? (
        <label className="sch-field">Biểu thức Cron
          <input value={cronExpr} onChange={(e) => setCronExpr(e.target.value)} placeholder="0 8 * * *" />
          <div className="sch-presets">
            {PRESETS.map(([lbl, expr]) => <button key={expr} type="button" className="sch-preset" onClick={() => setCronExpr(expr)}>{lbl}</button>)}
          </div>
        </label>
      ) : (
        <label className="sch-field">Thời điểm chạy<input type="datetime-local" value={onceAt} onChange={(e) => setOnceAt(e.target.value)} /></label>
      )}
      <label className="sch-field">CLI
        <select value={cli} onChange={(e) => setCli(e.target.value as CliPref)}>
          <option value="auto">Auto (xoay vòng quota)</option><option value="claude">Claude</option><option value="codex">Codex</option><option value="agy">Antigravity (agy)</option>
        </select>
      </label>
      <label className="sch-field">Mức (Tier)
        <select value={tier} onChange={(e) => setTier(e.target.value as TierName)}>
          <option value="light">Light</option><option value="balanced">Balanced</option><option value="deep">Deep</option><option value="orchestrator">Orchestrator</option>
        </select>
      </label>
      <label className="sch-field">Chế độ quyền
        <select value={mode} onChange={(e) => setMode(e.target.value as ExecutionMode)}>
          <option value="auto">Auto</option><option value="plan">Plan (chỉ đọc)</option><option value="edit">Edit</option><option value="turbo">Turbo</option>
        </select>
      </label>
      <label className="sch-field">Phiên chạy
        <select value={threadMode} onChange={(e) => setThreadMode(e.target.value as ThreadMode)}>
          <option value="new">Tạo Thread mới mỗi lần chạy</option><option value="reuse">Nối tiếp vào 1 Thread cố định</option>
        </select>
      </label>
      <label className="sch-field full">Prompt gửi cho Agent
        <textarea rows={3} value={prompt} onChange={(e) => setPrompt(e.target.value)} placeholder="Nhập yêu cầu cụ thể cho Agent khi đến giờ..." required />
      </label>
      {localErr && <p className="err sch-field full" role="alert">{localErr}</p>}
      <div className="sch-field full" style={{ flexDirection: "row", justifyContent: "flex-end", gap: 8 }}>
        <button type="button" className="btn outline" disabled={busy} onClick={onCancel}>Hủy</button>
        <button type="submit" className="btn primary" disabled={busy}>{initial ? "Lưu thay đổi" : "Tạo lịch chạy"}</button>
      </div>
    </form>
  );
}
