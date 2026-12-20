// Đọc diff dạng unified (đầu ra `git diff`) thành danh sách tệp, khối và dòng có số dòng hai bên.

export type LineKind = "add" | "del" | "ctx";
export interface DiffLine { kind: LineKind; old?: number; new?: number; text: string }
export interface DiffHunk { header: string; lines: DiffLine[] }
export type FileStatus = "added" | "deleted" | "renamed" | "modified";
export interface DiffFile {
  path: string;
  oldPath?: string;
  status: FileStatus;
  binary: boolean;
  hunks: DiffHunk[];
  add: number;
  del: number;
}

const HUNK = /^@@ -(\d+)(?:,\d+)? \+(\d+)(?:,\d+)? @@ ?(.*)$/;

function stripPrefix(p: string): string {
  return p.replace(/^[ab]\//, "").replace(/\t.*$/, "");
}

/** Khóa ổn định của một dòng để gắn ghi chú: bên mới cho dòng thêm/ngữ cảnh, bên cũ cho dòng xóa. */
export function lineKey(l: DiffLine): string {
  return l.kind === "del" ? `o${l.old}` : `n${l.new}`;
}

export function parseDiff(text: string): DiffFile[] {
  const files: DiffFile[] = [];
  let f: DiffFile | null = null;
  let h: DiffHunk | null = null;
  let oldNo = 0;
  let newNo = 0;
  for (const raw of text.split("\n")) {
    if (raw.startsWith("diff --git ")) {
      const m = raw.match(/ b\/(.+)$/);
      f = { path: m?.[1] ?? raw.slice(11), status: "modified", binary: false, hunks: [], add: 0, del: 0 };
      files.push(f);
      h = null;
      continue;
    }
    if (!f) continue;
    const hm = raw.match(HUNK);
    if (hm) {
      oldNo = Number(hm[1]);
      newNo = Number(hm[2]);
      h = { header: hm[3] ?? "", lines: [] };
      f.hunks.push(h);
      continue;
    }
    if (!h) {
      if (raw.startsWith("new file mode")) f.status = "added";
      else if (raw.startsWith("deleted file mode")) f.status = "deleted";
      else if (raw.startsWith("rename from ")) { f.status = "renamed"; f.oldPath = raw.slice(12); }
      else if (raw.startsWith("rename to ")) f.path = raw.slice(10);
      else if (raw.startsWith("Binary files ")) f.binary = true;
      else if (raw.startsWith("+++ ") && raw !== "+++ /dev/null") f.path = stripPrefix(raw.slice(4));
      else if (raw.startsWith("--- ") && raw !== "--- /dev/null" && f.status === "deleted") f.path = stripPrefix(raw.slice(4));
      continue;
    }
    const sign = raw[0];
    if (sign === "+") { h.lines.push({ kind: "add", new: newNo++, text: raw.slice(1) }); f.add++; }
    else if (sign === "-") { h.lines.push({ kind: "del", old: oldNo++, text: raw.slice(1) }); f.del++; }
    else if (sign === " ") h.lines.push({ kind: "ctx", old: oldNo++, new: newNo++, text: raw.slice(1) });
    // "\ No newline at end of file" và dòng trống cuối không phải nội dung.
  }
  return files;
}
