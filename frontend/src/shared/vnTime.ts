/** Đổi mọi kiểu "giờ đặt lại" của các CLI sang giờ Việt Nam. */
const ZONE = "Asia/Ho_Chi_Minh";
const MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
// Dạng của claude: "Dec 16, 6:50am (UTC)" hoặc "Dec 19, 8pm (UTC)".
const CLAUDE_RE = /^([A-Z][a-z]{2}) (\d{1,2}),? (?:at )?(\d{1,2})(?::(\d{2}))? ?([ap]m) \(UTC\)$/i;
const HALF_YEAR = 182 * 86_400_000;

function parseClaude(raw: string, now: number): number | null {
  const m = CLAUDE_RE.exec(raw);
  const month = m ? MONTHS.indexOf(m[1].toLowerCase()) : -1;
  if (!m || month < 0) return null;
  const hour = (Number(m[3]) % 12) + (m[5].toLowerCase() === "pm" ? 12 : 0);
  const at = (year: number) => Date.UTC(year, month, Number(m[2]), hour, Number(m[4] ?? 0));
  const year = new Date(now).getUTCFullYear();
  // Chuỗi không có năm: chọn năm gần hiện tại nhất (qua giao thừa).
  if (at(year) < now - HALF_YEAR) return at(year + 1);
  return at(year) > now + HALF_YEAR ? at(year - 1) : at(year);
}

function parseTime(raw: string, now: number): number | null {
  if (/^\d{9,13}$/.test(raw)) return Number(raw) * (raw.length <= 10 ? 1000 : 1);
  const claude = parseClaude(raw, now);
  if (claude !== null) return claude;
  // Chỉ tin chuỗi ISO; kiểu chữ khác dễ bị hiểu sai múi giờ.
  const iso = /^\d{4}-\d{2}-\d{2}T[\d:.]+(Z|[+-]\d{2}:?\d{2})$/.test(raw) ? Date.parse(raw) : Number.NaN;
  return Number.isNaN(iso) ? null : iso;
}

/** "13:50 16/12" theo giờ VN; không đọc được thì trả nguyên văn. */
export function formatVnReset(value: string, now = Date.now()): string {
  const raw = value.trim();
  const ms = parseTime(raw, now);
  if (ms === null) return raw;
  const parts = new Intl.DateTimeFormat("en-GB", { timeZone: ZONE, day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit", hourCycle: "h23" }).formatToParts(ms);
  const p = Object.fromEntries(parts.map((x) => [x.type, x.value]));
  return `${p.hour}:${p.minute} ${p.day}/${p.month}`;
}
