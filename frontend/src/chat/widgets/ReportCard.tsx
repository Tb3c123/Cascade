import { useState } from "react";
import "./report.css";

const R_TAG = /\n?\[CASCADE_NO_REPORT\]([\s\S]*?)\[\/CASCADE_NO_REPORT\]/g;

/** Tách thẻ Cascade gắn khi lượt có commit mới mà chưa có `.ai/*.html` mới. */
export function extractNoReport(content: string): { clean: string; commits: number } {
  let commits = 0;
  const clean = content.replace(R_TAG, (_, json: string) => {
    try { commits = Math.max(commits, Number((JSON.parse(json) as { commits?: number }).commits) || 1); } catch { commits = 1; }
    return "";
  });
  return { clean, commits };
}

const PROMPT =
  "Viết báo cáo HTML cho việc vừa xong vào .ai/ theo skill html-report (chạy check.py), rồi chỉ tóm tắt và nhắc đường dẫn tệp.";

/** Thẻ "Chưa có báo cáo": một nút gửi lượt nhắc, chỉ hiện ở tin cuối. */
export function ReportCard({ commits, busy, onWrite }: { commits: number; busy: boolean; onWrite: (text: string) => Promise<boolean> }) {
  const [sent, setSent] = useState(false);
  return (
    <div className="report-card" role="status">
      <span>
        <b>Chưa có báo cáo.</b> Lượt này có {commits} commit mới nhưng chưa có tệp HTML nào trong .ai/.
      </span>
      <button type="button" className="btn ghost" disabled={busy || sent}
        onClick={async () => setSent(await onWrite(PROMPT))}>
        {sent ? "Đã gửi" : "Viết báo cáo"}
      </button>
    </div>
  );
}
