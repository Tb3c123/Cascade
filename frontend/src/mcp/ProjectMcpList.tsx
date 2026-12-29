import { useCallback, useEffect, useState } from "react";
import { errText } from "./parts";
import { getProjectMcp, type ProjectMcpItem, type ProjectMcpView, setProjectMcp } from "./projectApi";
import { countOverrides, effective, enabledButIdle, modeLabel, modeOf, PROJECT_MODES, type ProjectMode } from "./projectModel";
import { projectMcpVi as t } from "./projectText";

function Row({ item, busy, onMode }: { item: ProjectMcpItem; busy: boolean; onMode: (mode: ProjectMode) => void }) {
  const current = modeOf(item.override);
  return (
    <li className="mcp-card mcpp-row">
      <div className="mcp-row">
        <b className="mcpp-name">{item.name}</b>
        <span className="mcp-pill">{t.source[item.source]}</span>
        <span className="mcp-pill">{t.agyPill}</span>
      </div>
      <div className="mcp-row">
        {effective(item).map((e) => (
          <span key={e.cli} className={`mcpp-badge${e.on ? " on" : ""}`}>{t.state(e.cli, e.on)}</span>
        ))}
      </div>
      {item.locked ? <span className="mcp-dim">{t.locked}</span> : (
        <div className="mcpp-seg" role="group" aria-label={t.modeGroup(item.name)}>
          {PROJECT_MODES.map((mode) => (
            <button key={mode} type="button" aria-pressed={current === mode} disabled={busy}
              onClick={() => { if (current !== mode) onMode(mode); }}>
              {modeLabel(mode, item.global_enabled)}
            </button>
          ))}
        </div>
      )}
      {enabledButIdle(item) && <span className="cb-warn">{t.idle}</span>}
    </li>
  );
}

/** Danh mục MCP của một dự án; nơi gọi đặt `key={wsId}` để không lẫn dữ liệu giữa các dự án. */
export function ProjectMcpList({ wsId }: { wsId: string }) {
  const [view, setView] = useState<ProjectMcpView | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const load = useCallback(async () => {
    try { setView(await getProjectMcp(wsId)); }
    catch (e) { setError(`${t.loadFailed} ${errText(e)}`); }
  }, [wsId]);
  useEffect(() => { void load(); }, [load]);
  const change = async (id: string, mode: ProjectMode) => {
    setBusy(true);
    setError("");
    try { await setProjectMcp(wsId, id, mode); }
    catch (e) { setError(`${t.saveFailed} ${errText(e)}`); }
    await load();
    setBusy(false);
  };
  const retry = () => { setError(""); void load(); };
  return (
    <>
      {error && (
        <div className="mcp-row" role="alert">
          <span className="cb-warn">{error}</span>
          <button type="button" className="btn ghost mcp-btn" onClick={retry}>{t.retry}</button>
        </div>
      )}
      {!view && !error && <p className="mcp-dim" role="status">{t.loading}</p>}
      {view && (
        <>
          <p className="mcp-dim" role="status">{view.items.length ? t.overrides(countOverrides(view.items)) : t.empty}</p>
          <ul className="mcpp-list">
            {view.items.map((item) => (
              <Row key={`${item.source}:${item.id}`} item={item} busy={busy} onMode={(mode) => void change(item.id, mode)} />
            ))}
          </ul>
        </>
      )}
    </>
  );
}
