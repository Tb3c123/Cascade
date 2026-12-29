import { useCallback, useEffect, useRef, useState } from "react";
import { roomApi } from "../api/roomIssues";
import { type RoomSnapshot, type RoomTarget, type RoomWsEvent, errorText, getSnapshot, openRoomSocket } from "../api/rooms";
import { fetchHalt } from "./ai/api";
import { applyRoomEvent } from "./roomEvents";

/** Snapshot + WebSocket của một phòng, tự nối lại và tải bù sau khi rớt mạng. */
export function useRoom(target: RoomTarget) {
  const [snap, setSnap] = useState<RoomSnapshot | null>(null);
  const [live, setLive] = useState(false);
  const [error, setError] = useState("");
  const buffers = useRef(new Set<RoomWsEvent[]>());
  const latest = useRef(0);
  const known = useRef(new Set<string>());
  const alive = useRef(true);
  const { roomId, hostUrl, token } = target;

  const refresh = useCallback(async () => {
    // Mỗi lượt tải có bộ đệm riêng; lượt cũ về muộn bị bỏ.
    const seq = ++latest.current;
    const missed: RoomWsEvent[] = [];
    buffers.current.add(missed);
    try {
      const fresh = await getSnapshot({ roomId, hostUrl, token });
      // Lấy đủ lịch sử lượt chạy; lỗi ở đây thì dùng tạm phần có trong snapshot.
      if (fresh.issues) fresh.runs = await roomApi.listRuns({ roomId, hostUrl, token }).catch(() => fresh.runs);
      // Snapshot chưa kèm trạng thái dừng AI thì hỏi thêm, để banner còn sau khi tải lại trang.
      if (fresh.room.ai_halted_at === undefined && fresh.members.some((m) => m.presence !== undefined)) {
        fresh.room.ai_halted_at = await fetchHalt({ roomId, hostUrl, token }).catch(() => undefined);
      }
      if (!alive.current || seq !== latest.current) return;
      known.current = new Set(fresh.members.map((m) => m.id));
      // Sự kiện đến trong lúc tải được áp lại lên bản mới.
      setSnap((old) => missed.reduce(applyRoomEvent, { ...fresh, comments: old?.comments }));
      setError("");
    } catch (e) {
      if (alive.current && seq === latest.current) setError(errorText(e));
    } finally {
      buffers.current.delete(missed);
    }
  }, [roomId, hostUrl, token]);

  const apply = useCallback((ev: RoomWsEvent) => {
    for (const b of buffers.current) b.push(ev);
    setSnap((s) => (s ? applyRoomEvent(s, ev) : s));
  }, []);

  useEffect(() => {
    alive.current = true;
    let ws: WebSocket | null = null;
    let timer = 0;
    let delay = 1000;
    const connect = () => {
      ws = openRoomSocket({ roomId, hostUrl, token }, (ev) => {
        apply(ev);
        // Có máy mới vào phòng thì tải lại danh sách thành viên.
        if (ev.type === "presence" && known.current.size && ev.online_member_ids.some((id) => !known.current.has(id))) void refresh();
      });
      ws.onopen = () => { delay = 1000; setLive(true); void refresh(); };
      ws.onclose = () => {
        if (!alive.current) return;
        setLive(false);
        timer = window.setTimeout(connect, delay);
        delay = Math.min(delay * 2, 15000);
      };
    };
    void refresh();
    connect();
    return () => { alive.current = false; window.clearTimeout(timer); ws?.close(); };
  }, [roomId, hostUrl, token, apply, refresh]);

  return { snap, live, error, apply };
}
