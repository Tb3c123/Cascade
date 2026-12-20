import { Fragment, useEffect, useState } from "react";
import { type DiffFile, type DiffLine, lineKey } from "./diffParse";
import { NoteCard, NoteEditor } from "./NoteCard";
import { reviewVi as t } from "./text";
import type { ReviewNote } from "./useReviewNotes";

const SIGN = { add: "+", del: "-", ctx: " " } as const;
const BIG = 400;

export interface DiffFileViewProps {
  file: DiffFile;
  notes: ReviewNote[];
  onAdd: (n: Omit<ReviewNote, "id" | "sent" | "resolved">) => void;
  onUpdate: (id: string, patch: Partial<ReviewNote>) => void;
  onRemove: (id: string) => void;
}

function rangeLabel(lines: DiffLine[]): string {
  const news = lines.map((l) => l.new).filter((n): n is number => n !== undefined);
  const olds = lines.map((l) => l.old).filter((n): n is number => n !== undefined);
  const nums = news.length ? news : olds;
  return t.lines(String(nums[0]), String(nums[nums.length - 1]), !news.length);
}

export function DiffFileView({ file, notes, onAdd, onUpdate, onRemove }: DiffFileViewProps) {
  const flat = file.hunks.flatMap((h) => h.lines);
  const [open, setOpen] = useState(flat.length <= BIG);
  const [sel, setSel] = useState<{ a: number; b: number; drag: boolean } | null>(null);
  const keys = new Set(flat.map(lineKey));
  const stale = notes.filter((n) => !keys.has(n.anchor));

  useEffect(() => {
    if (!sel?.drag) return;
    const up = () => setSel((s) => (s ? { ...s, drag: false } : s));
    window.addEventListener("pointerup", up);
    return () => window.removeEventListener("pointerup", up);
  }, [sel?.drag]);

  const lo = sel ? Math.min(sel.a, sel.b) : -1;
  const hi = sel ? Math.max(sel.a, sel.b) : -1;
  const picked = sel ? flat.slice(lo, hi + 1) : [];
  const save = (body: string) => {
    const last = picked[picked.length - 1];
    if (!last) return;
    const code = picked.map((l) => `${SIGN[l.kind]}${l.text}`).join("\n");
    onAdd({ path: file.path, anchor: lineKey(last), label: rangeLabel(picked), code, body });
    setSel(null);
  };
  const card = (n: ReviewNote) => (
    <NoteCard key={n.id} note={n} onUpdate={(p) => onUpdate(n.id, p)} onRemove={() => onRemove(n.id)} />
  );

  let idx = -1;
  return (
    <section className="rv-file">
      <button type="button" className="rv-file-head" aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className="rv-caret">{open ? "▾" : "▸"}</span>
        <code title={file.oldPath ? `${file.oldPath} → ${file.path}` : file.path}>{file.path}</code>
        {file.status !== "modified" && <span className={`ov-badge rv-${file.status}`}>{file.status}</span>}
        <span className="ov-stat-add">+{file.add}</span>
        <span className="ov-stat-del">-{file.del}</span>
        {notes.length > 0 && <span className="ov-badge">✎ {notes.length}</span>}
      </button>
      {open && stale.length > 0 && <div className="rv-stale"><div className="rv-stale-title">{t.stale}</div>{stale.map(card)}</div>}
      {open && file.binary && <p className="ov-empty">{t.binary}</p>}
      {open && file.hunks.map((h, hi2) => (
        <div key={`${hi2}-${h.header}`} className="rv-hunk">
          <div className="rv-hunk-head">@@ {h.header}</div>
          {h.lines.map((l) => {
            idx += 1;
            const i = idx;
            const inSel = i >= lo && i <= hi;
            const k = lineKey(l);
            return (
              <Fragment key={`${i}-${k}`}>
                <div className={`rv-line ${l.kind}${inSel ? " sel" : ""}`}
                  onPointerEnter={() => sel?.drag && setSel({ ...sel, b: i })}>
                  <span className="rv-ln">{l.old ?? ""}</span>
                  <span className="rv-ln">{l.new ?? ""}</span>
                  <button type="button" className="rv-plus" title={t.addNote} aria-label={t.addNote}
                    onPointerDown={(e) => { e.preventDefault(); setSel({ a: i, b: i, drag: true }); }}>+</button>
                  <span className="rv-txt">{SIGN[l.kind]}{l.text || " "}</span>
                </div>
                {notes.filter((n) => n.anchor === k).map(card)}
                {sel && !sel.drag && i === hi && (
                  <NoteEditor label={rangeLabel(picked)} onSave={save} onCancel={() => setSel(null)} />
                )}
              </Fragment>
            );
          })}
        </div>
      ))}
    </section>
  );
}
