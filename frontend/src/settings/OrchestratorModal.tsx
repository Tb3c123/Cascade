import { useEffect, useState } from "react";
// biome-ignore format: Keep OrchestratorModal within the 150-line cap.
import { type ModelCatalog, type OrchestratorSettings, getStitchConfig, refreshModels, saveOrchestratorSettings, saveStitchConfig } from "../api";
import { Modal } from "../shared/Modal";
import { IconRefresh } from "../shared/icons";
import { vi } from "../shared/vi";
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

type Tab = "guard" | "tiers" | "roles";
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
  const [busy, setBusy] = useState(false);
  const [stitchKey, setStitchKey] = useState("");
  const [stitchMasked, setStitchMasked] = useState("");

  useEffect(() => {
    if (p.open) {
      setDraft(p.settings);
      setStitchKey("");
      void getStitchConfig()
        .then((r) => setStitchMasked(r.configured ? r.masked || "Đã cấu hình" : ""))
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
    setBusy(true);
    try {
      p.onSaved(await saveOrchestratorSettings(draft));
      if (stitchKey.trim()) {
        await saveStitchConfig(stitchKey.trim());
        setStitchMasked("Đã lưu");
        setStitchKey("");
      }
      setStatus("saved");
    } catch {
      setStatus("failed");
    } finally {
      setBusy(false);
    }
  };
  const refresh = async () => {
    setBusy(true);
    try {
      p.onModelsRefreshed(await refreshModels());
    } catch {
      setStatus("failed");
    } finally {
      setBusy(false);
    }
  };
  const tabs: [Tab, string][] = [
    ["guard", vi.settings.tabGuard],
    ["tiers", vi.settings.tabTiers],
    ["roles", vi.settings.tabRoles],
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
      </div>
      <label className="ctl" style={{ marginTop: 10, width: "100%", justifyContent: "space-between" }}>
        <span>Google Stitch API Key {stitchMasked ? `(${stitchMasked})` : ""}</span>
        <input
          type="password"
          placeholder="Nhập STITCH_API_KEY mới..."
          value={stitchKey}
          onChange={(e) => setStitchKey(e.target.value)}
          style={{ flex: 1, maxWidth: 260 }}
        />
      </label>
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
          disabled={busy}
          onClick={refresh}
          style={{ flex: "none", border: "1px solid var(--border)" }}
        >
          <IconRefresh />
          {vi.settings.refreshModels}
        </button>
        <button type="button" className="btn primary" disabled={busy} onClick={save}>
          {vi.app.save}
        </button>
      </div>
    </Modal>
  );
}
