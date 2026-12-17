import { useState } from "react";
import { rawWorkspaceFileUrl } from "../api";
import { splitFileRef } from "../shared/fileRefs";
import { FileDoc } from "./FileDoc";
import { FileLines } from "./FileLines";
import { fileVi as t } from "./fileText";
import { useFileContent } from "./useFileContent";

export interface FilePaneProps {
  filePath: string;
  workspaceId?: string | null;
  onAddComment?: (text: string) => void;
  onOpenFile?: (path: string) => void;
}

export function FilePane({ filePath, workspaceId, onAddComment, onOpenFile }: FilePaneProps) {
  const { path, line } = splitFileRef(filePath);
  const { data, error, busy, choices, pick, resolved } = useFileContent(path, workspaceId);
  const [source, setSource] = useState(line !== null);
  const [zen, setZen] = useState(false);
  const rawUrl = rawWorkspaceFileUrl(resolved, workspaceId);
  const isHtml = data?.kind === "html";
  const isDoc = data?.kind === "markdown" || isHtml;

  return (
    <div className={zen ? "rp-scroll zen-preview" : "rp-scroll"}>
      <div className="design-bar">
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
        <a className="btn sm ghost" href={rawUrl} target="_blank" rel="noreferrer">
          {t.raw}
        </a>
      </div>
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
            <iframe className="design-frame" sandbox="allow-scripts" title={resolved} srcDoc={data.content ?? ""} />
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
