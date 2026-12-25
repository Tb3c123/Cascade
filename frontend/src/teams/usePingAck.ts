import { useEffect, useRef } from "react";
import { setPingStatus } from "../api/roomV2";
import type { RoomMessage, RoomTarget, RoomWsEvent } from "../api/rooms";

/** Máy này đã thấy tin ping thì báo "Đã nhận"; lỗi thì bỏ qua, lần mở sau gửi lại. */
export function usePingAck(room: RoomTarget, pings: RoomMessage[], apply: (ev: RoomWsEvent) => void) {
  const sent = useRef(new Set<string>());
  useEffect(() => {
    for (const m of pings) {
      if (m.ping_status !== "sent" || sent.current.has(m.id)) continue;
      sent.current.add(m.id);
      setPingStatus(room, m.id, "acked").then((message) => apply({ type: "message_updated", message })).catch(() => {});
    }
  }, [room, pings, apply]);
}
