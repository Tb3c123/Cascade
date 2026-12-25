import { useEffect, useState } from "react";
import { type TeamRoom, listRooms } from "../../api/rooms";

/** Tùy chọn gắn lịch với Teams Room do máy này làm Host. */
export function ScheduleRoomFields({ roomId, onChange }: { roomId: string; onChange: (roomId: string) => void }) {
  const [rooms, setRooms] = useState<TeamRoom[] | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    listRooms().then((r) => setRooms(r.hosted)).catch(() => setError("Không tải được danh sách Teams Room."));
  }, []);
  // Giữ giá trị đang lưu khi danh sách chưa tải xong hoặc mục đã bị xóa.
  const lostRoom = roomId && !rooms?.some((r) => r.id === roomId);

  return <>
    <label className="sch-field">Teams Room (tùy chọn)
      <select value={roomId} onChange={(e) => onChange(e.target.value)}>
        <option value="">— Chỉ chạy chat bình thường —</option>
        {lostRoom && <option value={roomId}>{rooms ? "Phòng không còn" : "Đang tải…"}</option>}
        {(rooms ?? []).map((r) => <option key={r.id} value={r.id}>{r.name}</option>)}
      </select>
    </label>
    {roomId && <p className="sch-meta sch-field full">Đến giờ sẽ tạo Issue trong phòng (tên lịch là tiêu đề, prompt là mô tả) để một máy tự nhận làm. CLI, mức và chế độ quyền bên dưới không áp dụng.</p>}
    {error && <p className="err sch-field full" role="alert">{error}</p>}
  </>;
}
