import { useEffect, useState } from "react";
import type { TeamAgent } from "../../api/roomIssues";
import { type TeamRoom, getSnapshot, listRooms } from "../../api/rooms";

interface Props { roomId: string; agentId: string; onChange: (roomId: string, agentId: string) => void }

/** Tùy chọn gắn lịch với Teams Room do máy này làm Host, và Agent nhận việc. */
export function ScheduleRoomFields({ roomId, agentId, onChange }: Props) {
  const [rooms, setRooms] = useState<TeamRoom[] | null>(null);
  const [agents, setAgents] = useState<TeamAgent[] | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    listRooms().then((r) => setRooms(r.hosted)).catch(() => setError("Không tải được danh sách Teams Room."));
  }, []);
  useEffect(() => {
    setAgents(null);
    if (!roomId) return;
    let alive = true;
    getSnapshot({ roomId, hostUrl: "", token: "" })
      .then((s) => { if (alive) setAgents(s.agents ?? []); })
      .catch(() => { if (alive) setError("Không tải được Agent của phòng."); });
    return () => { alive = false; };
  }, [roomId]);
  // Giữ giá trị đang lưu khi danh sách chưa tải xong hoặc mục đã bị xóa.
  const lostRoom = roomId && !rooms?.some((r) => r.id === roomId);
  const lostAgent = agentId && !agents?.some((a) => a.id === agentId);

  return <>
    <label className="sch-field">Teams Room (tùy chọn)
      <select value={roomId} onChange={(e) => onChange(e.target.value, "")}>
        <option value="">— Chỉ chạy chat bình thường —</option>
        {lostRoom && <option value={roomId}>{rooms ? "Phòng không còn" : "Đang tải…"}</option>}
        {(rooms ?? []).map((r) => <option key={r.id} value={r.id}>{r.name}</option>)}
      </select>
    </label>
    {roomId && (
      <label className="sch-field">Giao cho Agent (tùy chọn)
        <select value={agentId} onChange={(e) => onChange(roomId, e.target.value)}>
          <option value="">Chưa giao (chỉ tạo Issue)</option>
          {lostAgent && <option value={agentId}>{agents ? "Agent không còn" : "Đang tải…"}</option>}
          {(agents ?? []).map((a) => <option key={a.id} value={a.id} disabled={!a.enabled}>{a.name} · {a.role}{a.enabled ? "" : " (đang tắt)"}</option>)}
        </select>
      </label>
    )}
    {roomId && <p className="sch-meta sch-field full">Đến giờ sẽ tạo Issue trong phòng (tên lịch là tiêu đề, prompt là mô tả). Agent chạy theo cấu hình riêng của Agent, không theo CLI, mức và chế độ quyền bên dưới.</p>}
    {error && <p className="err sch-field full" role="alert">{error}</p>}
  </>;
}
