// Nhãn và định dạng của bảng Vòng đời phiên (hàm thuần).
import type { LifecycleStatus } from "../api/storage";

export const STATUS: Record<LifecycleStatus, { label: string; tone: string }> = {
  protected_oracle: { label: "Bảo vệ OracleAgent", tone: "is-protected" },
  frozen: { label: "Đóng băng", tone: "is-frozen" },
  scheduled: { label: "Dự kiến dọn", tone: "is-scheduled" },
  active: { label: "Đang giữ", tone: "is-active" },
};

const KINDS: Record<string, string> = {
  personal: "Cá nhân", schedule: "Lịch chạy", team_ping: "Teams ping", team_issue: "Teams issue", worker: "Worker",
};
export const kindLabel = (kind: string) => KINDS[kind] ?? "Không rõ";

const clock = new Intl.DateTimeFormat("en-GB", {
  timeZone: "Asia/Ho_Chi_Minh", day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit", hourCycle: "h23",
});

/** Giây Unix → `HH:mm dd/MM` giờ Việt Nam. */
export function vnDeadline(unix: number | null): string {
  if (unix === null) return "—";
  const parts = Object.fromEntries(clock.formatToParts(unix * 1000).map((p) => [p.type, p.value]));
  return `${parts.hour}:${parts.minute} ${parts.day}/${parts.month}`;
}
