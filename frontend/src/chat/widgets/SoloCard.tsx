import { useState } from "react";
import "./report.css";

const S_TAG = /\n?\[CASCADE_SOLO\]([\s\S]*?)\[\/CASCADE_SOLO\]/g;

/** Tách thẻ Cascade gắn khi lượt sửa nhiều tệp mã mà không điều phối worker nào. */
export function extractSolo(content: string): { clean: string; soloFiles: number } {
  let soloFiles = 0;
  const clean = content.replace(S_TAG, (_, json: string) => {
    try { soloFiles = Math.max(soloFiles, Number((JSON.parse(json) as { files?: number }).files) || 0); } catch { /* thẻ hỏng: chỉ ẩn */ }
    return "";
  });
  return { clean, soloFiles };
}

const PROMPT =
  'Dùng delegate_to_cli(cli="codex", task_group="review", tier="light") để review các tệp vừa sửa và báo lỗi nếu có.';

/** Thẻ "Chưa điều phối": một nút giao codex review, chỉ hiện ở tin cuối. */
export function SoloCard({ files, busy, onReview }: { files: number; busy: boolean; onReview: (text: string) => Promise<boolean> }) {
  const [sent, setSent] = useState(false);
  return (
    <div className="report-card" role="status">
      <span>
        <b>Chưa điều phối:</b> sửa {files} tệp mã không có worker.
      </span>
      <button type="button" className="btn ghost" disabled={busy || sent}
        onClick={async () => setSent(await onReview(PROMPT))}>
        {sent ? "Đã gửi" : "Giao review cho codex"}
      </button>
    </div>
  );
}
