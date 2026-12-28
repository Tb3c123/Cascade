import { useCallback, useEffect, useState } from "react";
import { errText } from "../mcp/parts";
import { getPlugins, type PluginItem } from "./api";
import { PluginCard } from "./PluginCard";
import { PluginInstallModal } from "./PluginInstallModal";
import { pluginVi as t } from "./text";
import "./plugins.css";

/** Khu vực Plugin ngoài trong tab Skills & Plugin. */
export function PluginSection() {
  const [items, setItems] = useState<PluginItem[] | null>(null);
  const [error, setError] = useState("");
  const [adding, setAdding] = useState(false);
  const load = useCallback(() => {
    setError("");
    getPlugins().then(setItems, (e) => setError(errText(e)));
  }, []);
  useEffect(load, [load]);
  return (
    <section className="plg-section" aria-label={t.title}>
      <header className="plg-head">
        <div><h3>{t.title} {items && <span className="plg-pill">{t.installed(items.length)}</span>}</h3><p className="plg-dim">{t.intro}</p></div>
        <button type="button" className="btn primary plg-btn plg-add" onClick={() => setAdding(true)}>{t.add}</button>
      </header>
      {error && <div className="plg-row"><span className="plg-error" role="alert">{error}</span><button type="button" className="btn ghost plg-btn" onClick={load}>{t.retry}</button></div>}
      {!items && !error && <p className="plg-dim" role="status">{t.loading}</p>}
      {items?.length === 0 && <p className="plg-empty">{t.empty}</p>}
      {items && items.length > 0 && <div className="plg-grid">{items.map((p) => <PluginCard key={p.id} item={p} onDone={setItems} />)}</div>}
      {adding && <PluginInstallModal onDone={setItems} onClose={() => setAdding(false)} />}
    </section>
  );
}
