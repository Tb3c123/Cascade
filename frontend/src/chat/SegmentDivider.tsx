import { useState } from "react";
import { cliLabel } from "../shared/format";
import { type Divider, segmentMeta } from "./segmentModel";
import { segmentVi as t } from "./segmentText";

const VN_TIME = new Intl.DateTimeFormat("vi-VN", {
  timeZone: "Asia/Ho_Chi_Minh",
  hour: "2-digit",
  minute: "2-digit",
  day: "2-digit",
  month: "2-digit",
});
const at = (sec: number) => VN_TIME.format(sec * 1000);

/** Dải mốc giữa hai chặng; bấm để xem tóm tắt lấy sẵn từ máy chủ, không gọi CLI. */
export function SegmentDivider({ segment, number, reason }: Divider) {
  const [open, setOpen] = useState(false);
  const meta = segmentMeta(segment.meta_json);
  const rows: [string, string][] = [
    [t.reason, reason ? (t.reasons[reason] ?? "") : ""],
    [t.cli, segment.cli ? cliLabel(segment.cli) : ""],
    [t.time, `${at(segment.started_at)}${segment.ended_at ? ` → ${at(segment.ended_at)}` : ""}`],
    [t.title, segment.title ?? ""],
    [t.files, meta.files.join(", ")],
    [t.commits, meta.commits.join(", ")],
  ];
  return (
    <div className="seg-mark">
      <button type="button" className="seg-mark-btn" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <span>{t.line(number, segment.start_seq, segment.end_seq ?? segment.start_seq)}</span>
        <span className="seg-mark-act">{open ? t.close : t.open}</span>
      </button>
      {open && (
        <div className="seg-mark-card">
          <dl>
            {rows
              .filter(([, value]) => value)
              .map(([label, value]) => (
                <div key={label}>
                  <dt>{label}</dt>
                  <dd>{value}</dd>
                </div>
              ))}
          </dl>
          <p>
            {t.hint} <code>search_chat_history</code>
          </p>
        </div>
      )}
    </div>
  );
}
