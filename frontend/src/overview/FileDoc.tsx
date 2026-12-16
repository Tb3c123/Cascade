import { CodeBlock } from "../chat/CodeBlock";
import { clickedFileRef, resolveFrom } from "../shared/fileRefs";
import { splitMarkdownBlocks } from "../shared/markdown";

/** Bản đã định dạng của tệp .md; liên kết tệp bên trong mở ngay tại khung xem. */
export function FileDoc({ path, content, onOpenFile }: { path: string; content: string; onOpenFile?: (path: string) => void }) {
  return (
    // biome-ignore lint/a11y/useKeyWithClickEvents: Ủy quyền click từ thẻ <a>, vốn đã bấm được bằng phím.
    <div
      className="file-doc"
      onClick={(e) => {
        const hit = clickedFileRef(e.target);
        if (!hit) return;
        e.preventDefault();
        // Tên dạng mã thường tính từ gốc dự án, còn liên kết tính từ tài liệu đang xem.
        if (hit.ref) onOpenFile?.(hit.isCode ? hit.ref : resolveFrom(path, hit.ref));
      }}
    >
      {splitMarkdownBlocks(content).map((b, i) =>
        b.kind === "html" ? (
          // biome-ignore lint/suspicious/noArrayIndexKey: Danh sách khối cố định theo nội dung.
          <div key={i} className="md-body" dangerouslySetInnerHTML={{ __html: b.html }} />
        ) : (
          // biome-ignore lint/suspicious/noArrayIndexKey: Danh sách khối cố định theo nội dung.
          <CodeBlock key={i} {...b} />
        ),
      )}
    </div>
  );
}
