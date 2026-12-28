import { useCallback, useEffect, useRef, useState } from "react";
import type { RoomRequest } from "../useRoomNav";
import { sameHost } from "../notifications/notificationModel";
import type { RoomEntry } from "./TeamsView";
import { roomForWorkspace } from "./roomTools";

/** Kênh hoặc Issue cần mở trong phòng `key`. */
export interface RoomFocus { key: string; nonce: number; channelId?: string; issueId?: string }

interface Handlers {
  select: (key: string) => void;
  /** Project chưa có phòng: mở hộp tạo phòng (`null` thì đóng). */
  create: (preset: { workspaceId: string; nonce: number } | null) => void;
  missing: () => void;
}

/** Áp yêu cầu mở phòng (từ Project hoặc từ thông báo) sau khi danh sách phòng đã tải. */
export function useRoomRequest(rooms: RoomEntry[] | null, request: RoomRequest | null | undefined, on: Handlers) {
  const [focus, setFocus] = useState<RoomFocus | null>(null);
  const handled = useRef(0);
  const clear = useCallback(() => setFocus(null), []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: mỗi `nonce` chỉ xử lý một lần.
  useEffect(() => {
    if (!rooms || !request || handled.current === request.nonce) return;
    handled.current = request.nonce;
    if ("workspaceId" in request) {
      const match = roomForWorkspace(rooms, request.workspaceId);
      if (match) on.select(match.key);
      on.create(match ? null : request);
      return;
    }
    const { nonce, roomId, hostUrl, channelId, issueId } = request;
    const match = rooms.find((r) => r.roomId === roomId && sameHost(r.hostUrl, hostUrl));
    on.create(null);
    if (!match) { on.missing(); return; }
    on.select(match.key);
    setFocus({ key: match.key, nonce, channelId, issueId });
  }, [rooms, request]);
  return { focus, clear };
}
