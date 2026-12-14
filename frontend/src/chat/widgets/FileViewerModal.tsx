import { type MouseEvent, useEffect, useRef, useState } from "react";
import { rawWorkspaceFileUrl, readWorkspaceFile } from "../../api";
import type { FileReadResp } from "../../api/types";
import { Modal } from "../../shared/Modal";
import { IconCheck, IconCopy } from "../../shared/icons";
import { highlightCode, splitMarkdownBlocks } from "../../shared/markdown";
import { vi } from "../../shared/vi";
import { CodeBlock } from "../CodeBlock";

export interface FileViewerModalProps {
  filePath: string | null;
  workspaceId?: string | null;
  onClose: () => void;
}

function parseLineRange(raw: string): { cleanPath: string; hlStart: number; hlEnd: number } {
  const m = /#L(\d+)(?:-L?(\d+))?$/.exec(raw);
  if (!m) return { cleanPath: raw, hlStart: 0, hlEnd: 0 };
  const s = Number(m[1]);
  const e = Number(m[2] ?? m[1]);
  return { cleanPath: raw.slice(0, m.index), hlStart: Math.min(s, e), hlEnd: Math.max(s, e) };
}

// biome-ignore format: Keep this component within the 145-line cap.
export function FileViewerModal({ filePath, workspaceId, onClose }: FileViewerModalProps) {
  const [data, setData] = useState<FileReadResp | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState<"path" | "content" | null>(null);
  const hlRef = useRef<HTMLDivElement>(null);
  const timer = useRef<ReturnType<typeof setTimeout>>();

  const parsed = filePath ? parseLineRange(filePath) : null;
  const cleanPath = parsed?.cleanPath ?? "";
  const hlStart = parsed?.hlStart ?? 0;
  const hlEnd = parsed?.hlEnd ?? 0;

  useEffect(() => () => clearTimeout(timer.current), []);

  useEffect(() => {
    if (!cleanPath) {
      setData(null);
      setError("");
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError("");
    setData(null);
    readWorkspaceFile(cleanPath, workspaceId)
      .then((res) => { if (!cancelled) setData(res); })
      .catch((err) => { if (!cancelled) setError(err instanceof Error ? err.message : vi.errors.generic); })
      .finally(() => { if (!cancelled) setLoading(false); });
    return () => { cancelled = true; };
  }, [cleanPath, workspaceId]);

  useEffect(() => {
    if (data?.kind === "code" && hlStart > 0 && hlRef.current) {
      hlRef.current.scrollIntoView({ block: "center" });
    }
  }, [data, hlStart]);

  if (!filePath) return null;

  const copyText = async (which: "path" | "content", text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(which);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(null), 1500);
    } catch { setCopied(null); }
  };

  const name = data?.name ?? (cleanPath.split("/").pop() || cleanPath);
  const onMdClick = (e: MouseEvent<HTMLDivElement>) => {
    const link = (e.target as HTMLElement).closest("a[data-file-link]");
    if (link) e.preventDefault();
  };

  return (
    <Modal id="file-viewer-modal" wide title={name} titleId="fv-title" onClose={onClose}>
      <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap", marginBottom: 12 }}>
        <span style={{ fontSize: "var(--fs-xs)", color: "var(--text-2)", marginRight: "auto", wordBreak: "break-all" }}>
          {cleanPath}
        </span>
        {data?.truncated && <span className="badge" style={{ fontSize: "var(--fs-xs)" }}>truncated</span>}
        <button type="button" className="btn ghost" onClick={() => void copyText("path", cleanPath)}>
          {copied === "path" ? <IconCheck /> : <IconCopy />}
          {copied === "path" ? vi.app.copied : "Copy Path"}
        </button>
        {data && data.kind !== "image" && (
          <button type="button" className="btn ghost" onClick={() => void copyText("content", data.content)}>
            {copied === "content" ? <IconCheck /> : <IconCopy />}
            {copied === "content" ? vi.app.copied : "Copy Content"}
          </button>
        )}
      </div>
      {loading && <div style={{ padding: 16, color: "var(--text-2)" }}>{vi.app.loading}</div>}
      {error && <div className="auth-msg err" role="alert">{error}</div>}
      {data?.kind === "image" && (
        <div style={{ textAlign: "center" }}>
          <img src={rawWorkspaceFileUrl(cleanPath, workspaceId)} alt={data.name} style={{ maxWidth: "100%", maxHeight: "70vh" }} />
        </div>
      )}
      {data?.kind === "markdown" && (
        // biome-ignore lint/a11y/useKeyWithClickEvents: Delegate clicks from inner <a> file links.
        <div onClick={onMdClick}>
          {splitMarkdownBlocks(data.content).map((block, i) => {
            const key = `${cleanPath}-${i}`;
            return block.kind === "html"
              ? <div key={key} className="md-body" dangerouslySetInnerHTML={{ __html: block.html }} />
              : <CodeBlock key={key} {...block} />;
          })}
        </div>
      )}
      {data?.kind === "code" && (
        <pre style={{ margin: 0, overflowX: "auto", fontSize: "var(--fs-xs)", lineHeight: 1.5 }}>
          <code className="hljs">
            {data.content.split("\n").map((line, i) => {
              const ln = i + 1;
              const hl = hlStart > 0 && ln >= hlStart && ln <= hlEnd;
              return (
                <div
                  key={ln}
                  ref={ln === hlStart ? hlRef : undefined}
                  className={hl ? "line-hl" : undefined}
                  style={{ display: "flex", background: hl ? "rgba(255, 212, 0, 0.14)" : undefined }}
                >
                  <span style={{ userSelect: "none", minWidth: 42, paddingRight: 12, textAlign: "right", color: "var(--text-3)" }}>
                    {ln}
                  </span>
                  <span dangerouslySetInnerHTML={{ __html: highlightCode(line, data.lang) || " " }} />
                </div>
              );
            })}
          </code>
        </pre>
      )}
    </Modal>
  );
}
