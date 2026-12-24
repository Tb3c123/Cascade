import { useEffect, useRef, useState } from "react";
import { rawWorkspaceFileUrl } from "../api";
import { splitFileRef } from "../shared/fileRefs";
import { FileDoc } from "./FileDoc";
import { FileLines } from "./FileLines";
import { fileVi as t } from "./fileText";
import { hasLocalReportAssets, injectLinkBridge, inlineReportAssets, resolveReportRef } from "./htmlBridge";
import { ShareBar } from "./artifacts/ShareBar";
import { useFileContent } from "./useFileContent";

export interface FilePaneProps {
  filePath: string;
  workspaceId?: string | null;
  onAddComment?: (text: string) => void;
  onOpenFile?: (path: string) => void;
}

export function FilePane({ filePath, workspaceId, onAddComment, onOpenFile }: FilePaneProps) {
  const [history, setHistory] = useState<string[]>([filePath]);
  useEffect(() => setHistory([filePath]), [filePath]);
  const current = history[history.length - 1] ?? filePath;
  const { path, line } = splitFileRef(current);
  const { data, error, busy, choices, pick, resolved } = useFileContent(path, workspaceId);
  const [source, setSource] = useState(line !== null);
  const [zen, setZen] = useState(false);
  const [share, setShare] = useState(false);
  const [htmlDoc, setHtmlDoc] = useState("");
  const iframeRef = useRef<HTMLIFrameElement>(null);
  const rawUrl = rawWorkspaceFileUrl(resolved, workspaceId);
  const isHtml = data?.kind === "html";
  const isDoc = data?.kind === "markdown" || isHtml;

  useEffect(() => {
    if (!isHtml || source) {
      setHtmlDoc("");
      return;
    }
    const raw = data?.content ?? "";
    const basePath = resolved || path;
    if (!hasLocalReportAssets(raw, basePath)) {
      setHtmlDoc(injectLinkBridge(raw));
      return;
    }
    setHtmlDoc("");
    let cancelled = false;
    let revokeFn = () => {};
    void inlineReportAssets(raw, basePath, workspaceId).then(({ html, revoke }) => {
      if (cancelled) revoke();
      else {
        revokeFn = revoke;
        setHtmlDoc(html);
      }
    });
    return () => {
      cancelled = true;
      revokeFn();
    };
  }, [isHtml, source, data?.content, resolved, path, workspaceId]);

  useEffect(() => {
    const onMsg = (e: MessageEvent) => {
      if (e.source !== iframeRef.current?.contentWindow) return;
      if (e.data?.type !== "cascade-open" || typeof e.data.href !== "string") return;
      const next = e.data.resolved ? e.data.href : resolveReportRef(resolved || path, e.data.href);
      if (next && next !== current) setHistory((prev) => [...prev, next]);
    };
    window.addEventListener("message", onMsg);
    return () => window.removeEventListener("message", onMsg);
  }, [resolved, path, current]);

  return (
    <div className={zen ? "rp-scroll zen-preview" : "rp-scroll"}>
      <div className="design-bar">
        {history.length > 1 && (
          <button type="button" className="btn sm ghost" onClick={() => setHistory((h) => h.slice(0, -1))}>
            ← Quay lại
          </button>
        )}
        <code style={{ fontSize: "var(--fs-xs)", wordBreak: "break-all" }}>{resolved}</code>
        {isDoc && (
          <button type="button" className="btn sm ghost" onClick={() => setSource(!source)}>
            {source ? t.read : t.source}
          </button>
        )}
        {isDoc && (
          <button type="button" className="btn sm ghost" aria-pressed={zen} onClick={() => setZen(!zen)}>
            {zen ? "Thu nhỏ" : "Toàn màn hình"}
          </button>
        )}
        {isHtml && (
          <button type="button" className="btn sm ghost" aria-pressed={share} onClick={() => setShare(!share)}>
            Chia sẻ
          </button>
        )}
        <a className="btn sm ghost" href={rawUrl} target="_blank" rel="noreferrer">
          {t.raw}
        </a>
      </div>
      {isHtml && share && data?.content && (
        <ShareBar title={data.name || resolved} sourcePath={resolved} rawHtml={data.content} workspaceId={workspaceId} />
      )}
      {busy && <p className="ov-empty">{t.loading}</p>}
      {error && <p className="err">{error}</p>}
      {choices.length > 0 && (
        <div className="file-choices">
          <p className="ov-empty">{t.choose}</p>
          {choices.map((c) => (
            <button key={c} type="button" className="btn ghost" onClick={() => pick(c)}>
              {c}
            </button>
          ))}
        </div>
      )}
      {data?.kind === "image" && <img className="design-frame" style={{ objectFit: "contain" }} alt={resolved} src={rawUrl} />}
      {data && data.kind !== "image" && (
        <>
          {data.truncated && <p className="ov-empty">{t.truncated}</p>}
          {isHtml && !source ? (
            htmlDoc ? (
              <iframe ref={iframeRef} className="design-frame" sandbox="allow-scripts" title={resolved} srcDoc={htmlDoc} />
            ) : (
              <p className="ov-empty">{t.loading}</p>
            )
          ) : isDoc && !source ? (
            <FileDoc path={data.path} content={data.content ?? ""} onOpenFile={onOpenFile} />
          ) : (
            <FileLines path={resolved} content={data.content ?? ""} line={line} onAddComment={onAddComment} />
          )}
        </>
      )}
    </div>
  );
}
