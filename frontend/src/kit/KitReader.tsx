import { useEffect, useState } from "react";
import { getPluginSkill } from "../plugins/api";
import { getSkill } from "../skills/api";
import { FilePane } from "../overview/FilePane";
import type { KitRemoteSkill } from "./api";
import { kitVi as t } from "./text";

/** Khung đọc tại chỗ; `history` là chồng đường dẫn, phần tử cuối đang hiển thị. */
export function KitReader({ history, onHistory, remote }: { history: string[]; onHistory: (next: string[]) => void; remote?: KitRemoteSkill }) {
  const current = history[history.length - 1];
  const [content, setContent] = useState("");
  const [error, setError] = useState("");
  useEffect(() => {
    if (!remote) return;
    let stale = false;
    setContent("");
    setError("");
    const load = remote.pluginId ? getPluginSkill(remote.pluginId, remote.slug) : getSkill(remote.slug);
    load.then((v) => { if (!stale) setContent(v.content); }, () => { if (!stale) setError(t.remoteFailed); });
    return () => { stale = true; };
  }, [remote]);
  return (
    <section className="ds-card kit-reader" aria-label={t.reader}>
      {history.length > 1 && (
        <div className="kit-reader-bar">
          <button type="button" className="btn sm ghost" onClick={() => onHistory(history.slice(0, -1))}>{t.back}</button>
        </div>
      )}
      {current ? remote ? <div className="kit-custom-content">{error || (content ? <pre>{content}</pre> : t.loading)}</div> : (
        // key: đổi tệp thì dựng lại để không giữ trạng thái của tệp trước.
        <FilePane key={current} filePath={current} onOpenFile={(next) => { if (next !== current) onHistory([...history, next]); }} />
      ) : (
        <p className="kit-hint">{t.readerHint}</p>
      )}
    </section>
  );
}
