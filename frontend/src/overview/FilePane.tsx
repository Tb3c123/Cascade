import { useEffect, useState } from "react";
import { type FileReadResp, rawWorkspaceFileUrl, readWorkspaceFile } from "../api";

export interface FilePaneProps {
  filePath: string;
  workspaceId?: string | null;
}

export function FilePane({ filePath, workspaceId }: FilePaneProps) {
  const [data, setData] = useState<FileReadResp | null>(null);
  const [err, setErr] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    setBusy(true);
    setErr("");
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

  const rawUrl = rawWorkspaceFileUrl(filePath, workspaceId);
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
          <pre className="design-md-pre">{data.content ?? ""}</pre>
        </>
      )}
    </div>
  );
}
