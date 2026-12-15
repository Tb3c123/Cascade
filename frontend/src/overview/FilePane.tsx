import { type FormEvent, useEffect, useState } from "react";
import { type FileReadResp, rawWorkspaceFileUrl, readWorkspaceFile } from "../api";

export interface FilePaneProps {
  filePath: string;
  workspaceId?: string | null;
  onAddComment?: (text: string) => void;
}

export function FilePane({ filePath, workspaceId, onAddComment }: FilePaneProps) {
  const [data, setData] = useState<FileReadResp | null>(null);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);
  const [commentLine, setCommentLine] = useState<number | null>(null);
  const [note, setNote] = useState("");

  useEffect(() => {
    let alive = true;
    setBusy(true);
    setErr("");
    setCommentLine(null);
    setNote("");
    void readWorkspaceFile(filePath, workspaceId)
      .then((res) => {
        if (alive) setData(res);
      })
      .catch((e) => {
        if (alive) setErr(e instanceof Error ? e.message : "Không đọc được tệp.");
      })
      .finally(() => {
        if (alive) setBusy(false);
      });
    return () => {
      alive = false;
    };
  }, [filePath, workspaceId]);

  const submitComment = (e: FormEvent, lineNum: number) => {
    e.preventDefault();
    const trimmed = note.trim();
    if (!trimmed) return;
    onAddComment?.(`[Comment on ${filePath}#L${lineNum}]: ${trimmed}`);
    setNote("");
    setCommentLine(null);
  };

  const rawUrl = rawWorkspaceFileUrl(filePath, workspaceId);
  const lines = data && data.kind !== "image" ? (data.content ?? "").split("\n") : [];

  return (
    <div className="rp-scroll">
      <div className="design-bar">
        <code style={{ fontSize: "var(--fs-xs)", wordBreak: "break-all" }}>{filePath}</code>
        <a className="btn sm ghost" href={rawUrl} target="_blank" rel="noreferrer">
          Mở gốc ↗
        </a>
      </div>
      {busy && <p className="ov-empty">Đang tải...</p>}
      {err && <p className="err">{err}</p>}
      {data?.kind === "image" && (
        <img className="design-frame" style={{ objectFit: "contain" }} alt={filePath} src={rawUrl} />
      )}
      {data && data.kind !== "image" && (
        <>
          {data.truncated && <p className="ov-empty">Tệp dài, đang hiển thị phần đầu.</p>}
          <div className="code-lines" role="region" aria-label={filePath}>
            {lines.map((line, idx) => {
              const ln = idx + 1;
              return (
                <div key={ln} className="code-line-wrap">
                  <div className="code-line">
                    <button
                      type="button"
                      className={`code-ln${commentLine === ln ? " active" : ""}`}
                      title={`Nhận xét dòng ${ln}`}
                      onClick={() => {
                        setCommentLine(commentLine === ln ? null : ln);
                        setNote("");
                      }}
                    >
                      {ln}
                    </button>
                    <span className="code-txt">{line || " "}</span>
                  </div>
                  {commentLine === ln && onAddComment && (
                    <form className="inline-comment-box" onSubmit={(e) => submitComment(e, ln)}>
                      <input
                        placeholder={`Nhận xét dòng L${ln}...`}
                        value={note}
                        onChange={(e) => setNote(e.target.value)}
                      />
                      <button type="submit" className="btn sm primary">
                        Gửi vào chat
                      </button>
                    </form>
                  )}
                </div>
              );
            })}
          </div>
        </>
      )}
    </div>
  );
}
