import { type FormEvent, useEffect, useRef, useState } from "react";
import { fileVi as t } from "./fileText";

export interface FileLinesProps {
  path: string;
  content: string;
  line: number | null;
  onAddComment?: (text: string) => void;
}

export function FileLines({ path, content, line, onAddComment }: FileLinesProps) {
  const [commentLine, setCommentLine] = useState<number | null>(null);
  const [note, setNote] = useState("");
  const box = useRef<HTMLElement>(null);

  useEffect(() => {
    if (line) box.current?.querySelector(`[data-line="${line}"]`)?.scrollIntoView({ block: "center" });
  }, [line]);

  const submit = (e: FormEvent, n: number) => {
    e.preventDefault();
    const trimmed = note.trim();
    if (!trimmed) return;
    onAddComment?.(`[Comment on ${path}#L${n}]: ${trimmed}`);
    setNote("");
    setCommentLine(null);
  };

  return (
    <section className="code-lines" aria-label={path} ref={box}>
      {content.split("\n").map((text, idx) => {
        const n = idx + 1;
        return (
          <div key={n} className="code-line-wrap" data-line={n}>
            <div className={`code-line${line === n ? " target" : ""}`}>
              <button
                type="button"
                className={`code-ln${commentLine === n ? " active" : ""}`}
                title={t.lineTitle(n)}
                onClick={() => {
                  setCommentLine(commentLine === n ? null : n);
                  setNote("");
                }}
              >
                {n}
              </button>
              <span className="code-txt">{text || " "}</span>
            </div>
            {commentLine === n && onAddComment && (
              <form className="inline-comment-box" onSubmit={(e) => submit(e, n)}>
                <input placeholder={t.linePlaceholder(n)} value={note} onChange={(e) => setNote(e.target.value)} />
                <button type="submit" className="btn sm primary">
                  {t.send}
                </button>
              </form>
            )}
          </div>
        );
      })}
    </section>
  );
}
