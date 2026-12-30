import { useEffect, useRef, useState } from "react";
// biome-ignore format: Keep SettingsPanel within the 150-line cap.
import { type ModelCatalog, type OrchestratorSettings, refreshModels, saveOrchestratorSettings } from "../api";
import { type UsageBreakdown, getUsageBreakdown } from "../api/workspace";
import { McpTab } from "../mcp/McpTab";
import { IconRefresh } from "../shared/icons";
import { vi } from "../shared/vi";
import { type ConnDraft, ConnectionsEditor, emptyConnDraft, loadConnections, saveConnections } from "./ConnectionsEditor";
import { SettingsOverview } from "./SettingsOverview";
import { TierMapEditor } from "./TierMapEditor";
import { RolesTab } from "./roles/RolesTab";
import { rolesText } from "./roles/text";
import { ContextGuardEditor } from "./guard/ContextGuardEditor";
import { SkillsTab } from "../skills/SkillsTab";

export interface SettingsPanelProps {
  settings: OrchestratorSettings;
  models: ModelCatalog;
  onSaved: (next: OrchestratorSettings) => void;
  onModelsRefreshed: (next: ModelCatalog) => void;
}
type Tab = "overview" | "guard" | "tiers" | "connections" | "roles" | "mcp" | "skills";
type Status = "idle" | "saved" | "invalid" | "failed";

function isValid(s: OrchestratorSettings): boolean {
  const g = s.context_guard;
  const pct = s.gemini_low_threshold_pct;
  const inRange = (n: number) => n >= 10 && n <= 100;
  return pct >= 0 && pct <= 100 && g.warn_turns > 0 && g.warn_turns < g.rollover_turns
    && inRange(g.remind_pct) && inRange(s.quota_rotate_pct)
    && Object.values(g.remind_tokens).every((n) => n >= 0);
}

export function SettingsPanel(p: SettingsPanelProps) {
  const [draft, setDraft] = useState(p.settings);
  const [tab, setTab] = useState<Tab>("overview");
  const [status, setStatus] = useState<Status>("idle");
  const [busy, setBusy] = useState<"save" | "refresh" | null>(null);
  const [conn, setConn] = useState<ConnDraft>(emptyConnDraft);
  const [usage, setUsage] = useState<UsageBreakdown | null>(null);
  const tabRefs = useRef(new Map<Tab, HTMLButtonElement>());

  useEffect(() => {
    if (window.matchMedia("(max-width: 390px)").matches) tabRefs.current.get(tab)?.scrollIntoView({ inline: "nearest", block: "nearest" });
  }, [tab]);

  useEffect(() => {
    setDraft(p.settings);
    void loadConnections().then(setConn).catch(() => {});
    void getUsageBreakdown().then(setUsage).catch(() => {});
  }, [p.settings]);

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
  const applyAndSave = async (next: OrchestratorSettings) => {
    const saved = await saveOrchestratorSettings(next);
    setDraft(saved);
    p.onSaved(saved);
    setStatus("saved");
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
    ["connections", vi.settings.tabConnections, conn.stitchMasked && conn.kbConfigured ? "ok" : "warn"],
    ["roles", rolesText.tab],
    ["mcp", "MCP"],
    ["skills", "Skills & Plugin"],
  ];
  const msg = status === "idle" && dirty ? "Có thay đổi chưa lưu" : { idle: "", saved: vi.app.saved, invalid: vi.errors.invalid, failed: vi.settings.saveFailed }[status];
  const msgCls = status === "saved" ? "ok" : status === "invalid" || status === "failed" ? "err" : dirty ? "warn" : "";

  return (
    <div className="set-shell">
      <nav className="set-nav" role="tablist" aria-label={vi.settings.title}>
        {tabs.map(([id, label, dot]) => (
          <button key={id} ref={(el) => { if (el) tabRefs.current.set(id, el); }} type="button" role="tab" aria-checked={tab === id} aria-selected={tab === id} onClick={() => setTab(id)}>
            <span>{label}</span>
            {dot && <span className={`set-nav-dot ${dot}`} aria-hidden="true" />}
          </button>
        ))}
      </nav>
      <div className="set-main">
        <div className="set-body" role="tabpanel">
          {tab === "overview" && <SettingsOverview draft={draft} models={p.models} conn={conn} usage={usage} onJump={setTab} />}
          {tab === "guard" && <ContextGuardEditor draft={draft} onChange={change} onOpenRoles={() => setTab("roles")} />}
          {tab === "tiers" && <TierMapEditor draft={draft} onChange={change} models={p.models} usage={usage} onApplySave={applyAndSave} />}
          {tab === "roles" && <RolesTab />}
          {tab === "mcp" && <McpTab onJump={setTab} />}
          {tab === "skills" && <SkillsTab />}
          {tab === "connections" && <ConnectionsEditor draft={conn} onChange={(next) => { setConn(next); setStatus("idle"); }} />}
        </div>
        {tab !== "mcp" && tab !== "skills" && tab !== "roles" && <div className="set-foot">
          <span className={`set-foot-msg ${msgCls}`} role="status">{msg}</span>
          {dirty && <button type="button" className="btn ghost" disabled={!!busy} onClick={reset}>Hoàn tác</button>}
          <button type="button" className="btn ghost" aria-busy={busy === "refresh"} disabled={!!busy} onClick={refresh} style={{ flex: "none", border: "1px solid var(--border)" }}>
            <IconRefresh />{vi.settings.refreshModels}
          </button>
          <button type="button" className="btn primary" aria-busy={busy === "save"} disabled={!!busy} onClick={save}>{vi.app.save}</button>
        </div>}
      </div>
    </div>
  );
}
