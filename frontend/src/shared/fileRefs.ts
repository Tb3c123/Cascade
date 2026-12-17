/** Nhận diện tên tệp trong câu trả lời để bấm vào là xem được. */
const EXT = "md|markdown|tsx?|jsx?|mjs|rs|py|json|ya?ml|toml|css|html|sh|sql|txt|log|png|jpe?g|webp|svg|gif";
const PATH_RE = new RegExp(`^[\\p{L}\\p{N}_.~@+()\\[\\]/-]*[\\p{L}\\p{N}_)\\]-]\\.(?:${EXT})$`, "iu");
const LINE_RE = /(?:#L|:)(\d+)(?:(?:-L?|:)\d+)?$/;
const MAX_CARDS = 6;

/** Trả về "đường/dẫn" hoặc "đường/dẫn#L12"; null nếu không phải tên tệp. */
export function parseFileRef(raw: string): string | null {
  let s = raw.trim().replace(/^file:\/\//, "");
  const line = LINE_RE.exec(s);
  if (line) s = s.slice(0, line.index);
  if (s.includes("//") || !PATH_RE.test(s)) return null;
  return line ? `${s}#L${line[1]}` : s;
}

export function splitFileRef(ref: string): { path: string; line: number | null } {
  const m = /#L(\d+)$/.exec(ref);
  return m ? { path: ref.slice(0, m.index), line: Number(m[1]) } : { path: ref, line: null };
}

function safeDecode(s: string): string {
  try {
    return decodeURI(s);
  } catch {
    return s;
  }
}

export function fileLinkHtml(ref: string, inner: string): string {
  return `<a href="#" class="file-ref" data-file-link="${ref}">${inner}</a>`;
}

export const hrefToFileRef = (href: string): string | null => parseFileRef(safeDecode(href));

/** Lấy đường dẫn từ cú bấm; lọc lại vì HTML trong câu trả lời có thể tự gắn thuộc tính. */
export function clickedFileRef(target: EventTarget): { ref: string | null; isCode: boolean } | null {
  const link = (target as HTMLElement).closest("a[data-file-link]");
  if (!link) return null;
  return { ref: parseFileRef(link.getAttribute("data-file-link") ?? ""), isCode: !!link.querySelector("code") };
}

/** Liên kết thường trong tài liệu được tính theo thư mục của tài liệu đó. */
export function resolveFrom(docPath: string, ref: string): string {
  const dir = docPath.slice(0, docPath.lastIndexOf("/") + 1);
  return ref.startsWith("/") ? ref : `${dir}${ref}`;
}

/** Thẻ cuối câu trả lời: liên kết file:// và các tệp .md được nhắc tới. */
export function extractArtifacts(text: string): Array<{ label: string; path: string }> {
  const prose = text.replace(/```[\s\S]*?(```|$)/g, "");
  const seen = new Map<string, { label: string; path: string }>();
  for (const m of prose.matchAll(/\[([^\]]+)\]\(([^)\s]+)\)|`([^`\n]+)`/g)) {
    const target = m[2] ?? m[3] ?? "";
    const ref = hrefToFileRef(target);
    if (!ref) continue;
    const { path } = splitFileRef(ref);
    if (!target.startsWith("file://") && !/\.(md|markdown|html?)$/i.test(path)) continue;
    const name = path.split("/").pop() ?? path;
    if (!seen.has(path)) seen.set(path, { label: m[1]?.replace(/`/g, "").trim() || name, path: ref });
    if (seen.size >= MAX_CARDS) break;
  }
  return [...seen.values()];
}

const AI_HTML = /(?:\/[\p{L}\p{N}_.~@+/-]*\/)?\.ai\/[\p{L}\p{N}_./-]*\.html?(?![\p{L}\p{N}_])/giu;

/** Mọi báo cáo `.ai/*.html` được nhắc tới, không trùng, theo thứ tự xuất hiện. */
export function extractHtmlReports(text: string): string[] {
  return [...new Set((text.match(AI_HTML) ?? []).map((p) => p.replace(/^\/+/, "/")))];
}
