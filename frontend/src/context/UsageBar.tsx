import { segments } from "./model";
import { ctxText } from "./text";
import type { ContextBreakdown } from "./types";

/** Thanh ngang phân đoạn theo nhóm; rãnh tối là phần còn trống. */
export function UsageBar(p: { used: number | null; window: number; breakdown: ContextBreakdown | null; pct: number | null }) {
  const parts = segments(p.used, p.window, p.breakdown);
  return (
    <div className="ctxi-bar" role="img" aria-label={p.pct === null ? ctxText.unmeasured : `${p.pct}%`}>
      {parts.map((s, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: Thứ tự đoạn cố định theo dữ liệu.
        <i key={i} className={`t-${s.tone}`} style={{ width: `${s.pct}%` }} title={s.label} />
      ))}
    </div>
  );
}
