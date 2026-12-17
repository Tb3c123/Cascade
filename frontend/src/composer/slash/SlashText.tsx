import "./slash.css";
import { forwardRef } from "react";
import type { CliName } from "../../api/types";
import { useSlashNames } from "./useSlashNames";

export interface Seg {
  text: string;
  hl: boolean;
}

/** Cắt chuỗi thành đoạn thường và đoạn lệnh "/" mà CLI hiện tại nhận. */
export function splitSlash(text: string, names: Set<string>): Seg[] {
  const out: Seg[] = [];
  let last = 0;
  for (const m of text.matchAll(/(^|\s)(\/[^\s/]+)/g)) {
    if (!names.has(m[2].slice(1))) continue;
    const start = (m.index ?? 0) + m[1].length;
    if (start > last) out.push({ text: text.slice(last, start), hl: false });
    out.push({ text: m[2], hl: true });
    last = start + m[2].length;
  }
  if (last < text.length) out.push({ text: text.slice(last), hl: false });
  return out;
}

export function SlashText({ text, names, cli }: { text: string; names: Set<string>; cli?: CliName }) {
  return (
    <>
      {splitSlash(text, names).map((seg, i) =>
        seg.hl ? (
          <mark key={`${i}-${seg.text}`} className={`slash-hl${cli ? ` c-${cli}` : ""}`}>
            {seg.text}
          </mark>
        ) : (
          seg.text
        ),
      )}
    </>
  );
}

/** Lớp phản chiếu nằm sau ô nhập: chỉ vẽ nền cho lệnh "/" hợp lệ của CLI đang chọn. */
export const SlashMirror = forwardRef<HTMLDivElement, { text: string; workspaceId?: string | null; cli: CliName }>(
  ({ text, workspaceId, cli }, ref) => (
    <div className="slash-mirror" aria-hidden="true" ref={ref}>
      <SlashText text={text} names={useSlashNames(workspaceId, cli)} cli={cli} />
      {"\u200b"}
    </div>
  ),
);
