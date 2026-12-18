import { useEffect, useState } from "react";
// biome-ignore format: Keep OrchestratorModal within the 150-line cap.
import { type ModelCatalog, type OrchestratorSettings, refreshModels, saveOrchestratorSettings } from "../api";
import { Modal } from "../shared/Modal";
import { IconRefresh } from "../shared/icons";
import { vi } from "../shared/vi";
import {
  type ConnDraft,
  ConnectionsEditor,
  emptyConnDraft,
  loadConnections,
  saveConnections,
} from "./ConnectionsEditor";
import { McpTab } from "../mcp/McpTab";
import { ContextGuardEditor } from "./ContextGuardEditor";
import { RoleRouteEditor } from "./RoleRouteEditor";
import { TierMapEditor } from "./TierMapEditor";

export interface OrchestratorModalProps {
  open: boolean;
  settings: OrchestratorSettings;
  models: ModelCatalog;
  onClose: () => void;
  onSaved: (next: OrchestratorSettings) => void;
  onModelsRefreshed: (next: ModelCatalog) => void;
}

type Tab = "guard" | "tiers" | "roles" | "connections" | "mcp";
type Status = "idle" | "saved" | "invalid" | "failed";

function isValid(s: OrchestratorSettings): boolean {
  const g = s.context_guard;
  const pct = s.gemini_low_threshold_pct;
  return (
    pct >= 0 &&
    pct <= 100 &&
    g.warn_turns > 0 &&
    g.warn_bytes > 0 &&
    g.warn_turns < g.rollover_turns &&
    g.warn_bytes < g.rollover_bytes
  );
}

export function OrchestratorModal(p: OrchestratorModalProps) {
  const [draft, setDraft] = useState(p.settings);
  const [tab, setTab] = useState<Tab>("guard");
  const [status, setStatus] = useState<Status>("idle");
  const [busy, setBusy] = useState<"save" | "refresh" | null>(null);
  const [conn, setConn] = useState<ConnDraft>(emptyConnDraft);

  useEffect(() => {
    if (p.open) {
      setDraft(p.settings);
      void loadConnections()
        .then(setConn)
        .catch(() => {});
    } else setStatus("idle");
  }, [p.open, p.settings]);

  if (!p.open) return null;
  const change = (next: OrchestratorSettings) => {
    setDraft(next);
    setStatus("idle");
  };
  const save = async () => {
    if (!isValid(draft)) return setStatus("invalid");
    setBusy("save");
    try {
      p.onSaved(await saveOrchestratorSettings(draft));
      setConn(await saveConnections(conn));
      setStatus("saved");
    } catch {
      setStatus("failed");
    } finally {
      setBusy(null);
    }
  };
  const refresh = async () => {
    setBusy("refresh");
    try {
      p.onModelsRefreshed(await refreshModels());
    } catch {
      setStatus("failed");
    } finally {
      setBusy(null);
    }
  };
  const tabs: [Tab, string][] = [
    ["guard", vi.settings.tabGuard], ["tiers", vi.settings.tabTiers], ["roles", vi.settings.tabRoles],
    ["connections", vi.settings.tabConnections], ["mcp", "MCP"],
  ];
  const msg = { idle: "", saved: vi.app.saved, invalid: vi.errors.invalid, failed: vi.settings.saveFailed }[status];

  return (
    <Modal id="orchestrator-modal" wide title={vi.settings.title} titleId="orch-title" onClose={p.onClose}>
      <div className="seg" role="tablist" style={{ marginBottom: 14 }}>
        {tabs.map(([id, label]) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-checked={tab === id}
            aria-selected={tab === id}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>
      <div role="tabpanel" style={{ maxHeight: "55vh", overflowY: "auto", paddingRight: 4 }}>
        {tab === "guard" && <ContextGuardEditor draft={draft} onChange={change} />}
        {tab === "tiers" && <TierMapEditor draft={draft} onChange={change} models={p.models} />}
        {tab === "roles" && <RoleRouteEditor draft={draft} onChange={change} />}
        {tab === "mcp" && <McpTab />}
        {tab === "connections" && (
          <ConnectionsEditor
            draft={conn}
            onChange={(next) => {
              setConn(next);
              setStatus("idle");
            }}
          />
        )}
      </div>
      <div
        className={`auth-msg ${status === "saved" ? "ok" : status === "idle" ? "" : "err"}`}
        role="status"
        style={{ marginTop: 10 }}
      >
        {msg}
      </div>
      <div style={{ display: "flex", gap: 8 }}>
        <button
          type="button"
          className="btn ghost"
          aria-busy={busy === "refresh"}
          disabled={!!busy}
          onClick={refresh}
          style={{ flex: "none", border: "1px solid var(--border)" }}
        >
          <IconRefresh />
          {vi.settings.refreshModels}
        </button>
        <button type="button" className="btn primary" aria-busy={busy === "save"} disabled={!!busy} onClick={save}>
          {vi.app.save}
        </button>
      </div>
    </Modal>
  );
}
