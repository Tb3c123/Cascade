// Tính toán thuần cho nhật ký Bàn tròn: giờ VN, nhãn loại tin, thứ tự và hoạt động của ghế.
import type { CrewKind, CrewMember } from "./crewApi";

export const KIND_LABEL: Record<CrewKind, string> = {
  assign: "Giao việc",
  handoff: "Bàn giao",
  bugfix: "Sửa lỗi",
  escalate: "Leo thang",
  thinking: "Suy nghĩ",
  done: "Hoàn tất",
};

const clock = new Intl.DateTimeFormat("en-GB", {
  timeZone: "Asia/Ho_Chi_Minh", hour: "2-digit", minute: "2-digit", second: "2-digit", hourCycle: "h23",
});

/** Unix giây → `HH:MM:SS` giờ Việt Nam. */
export const vnClock = (unix: number) => clock.format(unix * 1000);

/** Ghế chỉ được coi là đang chạy khi phiên còn `active`. */
export const isRunning = (m: CrewMember, live: boolean) => live && m.state === "working";

/** Ghế đang chạy lên đầu, các ghế còn lại giữ nguyên thứ tự. */
export const sortSeats = (members: CrewMember[], live: boolean) =>
  [...members].sort((a, b) => Number(isRunning(b, live)) - Number(isRunning(a, live)));

const IDLE_TEXT = { working: "Đang chạy…", standby: "Đang chờ (0 token)", done: "Đã xong", error: "Gặp lỗi" };

/** Dòng hoạt động hiện tại của một ghế. */
export function seatActivity(m: CrewMember, live: boolean): string {
  if (m.thinking_summary) return m.thinking_summary;
  return m.state === "working" && !live ? "Chưa chạy" : IDLE_TEXT[m.state];
}
