import { useEffect, useState } from "react";
// biome-ignore format: Keep OrchestratorModal within the 150-line cap.
import { type ModelCatalog, type OrchestratorSettings, refreshModels, saveOrchestratorSettings } from "../api";
import { type UsageBreakdown, getUsageBreakdown } from "../api/workspace";
import { McpTab } from "../mcp/McpTab";
import { Modal } from "../shared/Modal";
import { IconRefresh } from "../shared/icons";
import { vi } from "../shared/vi";
import { type ConnDraft, ConnectionsEditor, emptyConnDraft, loadConnections, saveConnections } from "./ConnectionsEditor";
import { ContextGuardEditor } from "./ContextGuardEditor";
import { RoleRouteEditor } from "./RoleRouteEditor";
import { SettingsOverview } from "./SettingsOverview";
import { TierMapEditor } from "./TierMapEditor";

export interface OrchestratorModalProps {
  open: boolean;
  settings: OrchestratorSettings;
  models: ModelCatalog;
  onClose: () => void;
  onSaved: (next: OrchestratorSettings) => void;
  onModelsRefreshed: (next: ModelCatalog) => void;
}
type Tab = "overview" | "guard" | "tiers" | "roles" | "connections" | "mcp";
type Status = "idle" | "saved" | "invalid" | "failed";

function isValid(s: OrchestratorSettings): boolean {
  const g = s.context_guard;
  const pct = s.gemini_low_threshold_pct;
  return pct >= 0 && pct <= 100 && g.warn_turns > 0 && g.warn_bytes > 0 && g.warn_turns < g.rollover_turns && g.warn_bytes < g.rollover_bytes;
}

export function OrchestratorModal(p: OrchestratorModalProps) {
  const [draft, setDraft] = useState(p.settings);
  const [tab, setTab] = useState<Tab>("overview");
  const [status, setStatus] = useState<Status>("idle");
  const [busy, setBusy] = useState<"save" | "refresh" | null>(null);
  const [conn, setConn] = useState<ConnDraft>(emptyConnDraft);
  const [usage, setUsage] = useState<UsageBreakdown | null>(null);

  useEffect(() => {
    if (p.open) {
      setDraft(p.settings);
      void loadConnections().then(setConn).catch(() => {});
      void getUsageBreakdown().then(setUsage).catch(() => {});
    } else setStatus("idle");
  }, [p.open, p.settings]);

  if (!p.open) return null;
  const dirty = JSON.stringify(draft) !== JSON.stringify(p.settings) || conn.kbDirty || Boolean(conn.stitchKey.trim()) || Boolean(conn.kbToken.trim());
  const change = (next: OrchestratorSettings) => { setDraft(next); setStatus("idle"); };
  const reset = () => { setDraft(p.settings); setStatus("idle"); void loadConnections().then(setConn).catch(() => {}); };
  const save = async () => {
    if (!isValid(draft)) return setStatus("invalid");
    setBusy("save");
    try {
      p.onSaved(await saveOrchestratorSettings(draft));
      setConn(await saveConnections(conn));
      setStatus("saved");
    } catch { setStatus("failed"); }
    finally { setBusy(null); }
  };
  const refresh = async () => {
    setBusy("refresh");
    try {
      p.onModelsRefreshed(await refreshModels());
      void getUsageBreakdown().then(setUsage).catch(() => {});
    } catch { setStatus("failed"); }
    finally { setBusy(null); }
  };
  const tabs: [Tab, string, string?][] = [
    ["overview", "Tổng quan"],
    ["guard", vi.settings.tabGuard],
    ["tiers", vi.settings.tabTiers],
    ["roles", vi.settings.tabRoles],
    ["connections", vi.settings.tabConnections, conn.stitchMasked && conn.kbConfigured ? "ok" : "warn"],
    ["mcp", "MCP"],
  ];
  const msg = status === "idle" && dirty ? "Có thay đổi chưa lưu" : { idle: "", saved: vi.app.saved, invalid: vi.errors.invalid, failed: vi.settings.saveFailed }[status];
  const msgCls = status === "saved" ? "ok" : status === "invalid" || status === "failed" ? "err" : dirty ? "warn" : "";

  return (
    <Modal id="orchestrator-modal" wide title={vi.settings.title} titleId="orch-title" onClose={p.onClose}>
      <div className="set-shell">
        <nav className="set-nav" role="tablist" aria-label={vi.settings.title}>
          {tabs.map(([id, label, dot]) => (
            <button key={id} type="button" role="tab" aria-checked={tab === id} aria-selected={tab === id} onClick={() => setTab(id)}>
              <span>{label}</span>
              {dot && <span className={`set-nav-dot ${dot}`} aria-hidden="true" />}
            </button>
          ))}
        </nav>
        <div className="set-main">
          <div className="set-body" role="tabpanel">
            {tab === "overview" && <SettingsOverview draft={draft} models={p.models} conn={conn} usage={usage} onJump={setTab} />}
            {tab === "guard" && <ContextGuardEditor draft={draft} onChange={change} />}
            {tab === "tiers" && <TierMapEditor draft={draft} onChange={change} models={p.models} usage={usage} />}
            {tab === "roles" && <RoleRouteEditor draft={draft} onChange={change} />}
            {tab === "mcp" && <McpTab />}
            {tab === "connections" && <ConnectionsEditor draft={conn} onChange={(next) => { setConn(next); setStatus("idle"); }} />}
          </div>
          <div className="set-foot">
            <span className={`set-foot-msg ${msgCls}`} role="status">{msg}</span>
            {dirty && <button type="button" className="btn ghost" disabled={!!busy} onClick={reset}>Hoàn tác</button>}
            <button type="button" className="btn ghost" aria-busy={busy === "refresh"} disabled={!!busy} onClick={refresh} style={{ flex: "none", border: "1px solid var(--border)" }}>
              <IconRefresh />{vi.settings.refreshModels}
            </button>
            <button type="button" className="btn primary" aria-busy={busy === "save"} disabled={!!busy} onClick={save}>{vi.app.save}</button>
          </div>
        </div>
      </div>
    </Modal>
  );
}
