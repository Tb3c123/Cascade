import { useState } from "react";
import { getKanboardConfig, getStitchConfig, saveKanboardConfig, saveStitchConfig } from "../api";
import type { NotifPerm } from "../shared/hooks/useThreadAlerts";
import { vi } from "../shared/vi";

export interface ConnDraft {
  stitchKey: string;
  stitchMasked: string;
  kbConfigured: boolean;
  kbUrl: string;
  kbUser: string;
  kbToken: string;
  kbDirty: boolean;
}

export const emptyConnDraft = (): ConnDraft => ({
  stitchKey: "",
  stitchMasked: "",
  kbConfigured: false,
  kbUrl: "",
  kbUser: "",
  kbToken: "",
  kbDirty: false,
});

export async function loadConnections(): Promise<ConnDraft> {
  const [st, kb] = await Promise.allSettled([getStitchConfig(), getKanboardConfig()]);
  const stitchMasked =
    st.status === "fulfilled" && st.value.configured ? st.value.masked || vi.settings.connConfigured : "";
  const k = kb.status === "fulfilled" ? kb.value : null;
  return {
    ...emptyConnDraft(),
    stitchMasked,
    kbConfigured: !!k?.configured,
    kbUrl: k?.url ?? "",
    kbUser: k?.user ?? "",
  };
}

export async function saveConnections(d: ConnDraft): Promise<ConnDraft> {
  let { stitchMasked, kbConfigured } = d;
  if (d.stitchKey.trim()) {
    await saveStitchConfig(d.stitchKey.trim());
    stitchMasked = vi.app.saved;
  }
  if (d.kbDirty || d.kbToken.trim()) {
    const url = d.kbUrl.trim();
    const user = d.kbUser.trim();
    const token = d.kbToken.trim();
    await saveKanboardConfig({ url, user, token });
    kbConfigured = Boolean(url && user && (token || kbConfigured));
  }
  return { ...d, stitchKey: "", stitchMasked, kbConfigured, kbToken: "", kbDirty: false };
}

const getPerm = (): NotifPerm => (typeof Notification !== "undefined" ? Notification.permission : "unsupported");

export function ConnectionsEditor({ draft: d, onChange }: { draft: ConnDraft; onChange: (next: ConnDraft) => void }) {
  const [perm, setPerm] = useState<NotifPerm>(getPerm);
  const patch = (p: Partial<ConnDraft>) => onChange({ ...d, ...p });
  const askNotif = async () => {
    if (typeof Notification === "undefined") return setPerm("unsupported");
    try {
      setPerm(await Notification.requestPermission());
    } catch {
      /* ignore */
    }
  };
  const permLabel = {
    granted: vi.settings.connNotifyOn,
    denied: vi.settings.connNotifyOff,
    default: vi.settings.connNotifyAsk,
    unsupported: vi.settings.connNotifyUnsupported,
  }[perm];

  return (
    <div className="set-grid-2">
      <section className="settings-card">
        <div className="conn-head">
          <span>{vi.settings.connStitch}</span>
          <span className={`conn-badge${d.stitchMasked ? " ok" : ""}`}>
            {d.stitchMasked || vi.settings.connUnconfigured}
          </span>
        </div>
        <label className="field" style={{ marginBottom: 0 }}>
          <input
            type="password"
            aria-label={vi.settings.connStitch}
            placeholder={vi.settings.connStitchPh}
            value={d.stitchKey}
            onChange={(e) => patch({ stitchKey: e.target.value })}
          />
        </label>
      </section>
      <section className="settings-card">
        <div className="conn-head">
          <span>{vi.settings.connKbTitle}</span>
          <span className={`conn-badge${d.kbConfigured ? " ok" : ""}`}>
            {d.kbConfigured ? vi.settings.connConfigured : vi.settings.connUnconfigured}
          </span>
        </div>
        <label className="field">
          {vi.settings.connKbUrl}
          <input
            type="url"
            placeholder="http://.../jsonrpc.php"
            value={d.kbUrl}
            onChange={(e) => patch({ kbUrl: e.target.value, kbDirty: true })}
          />
        </label>
        <label className="field">
          {vi.settings.connKbUser}
          <input
            type="text"
            placeholder="jsonrpc"
            value={d.kbUser}
            onChange={(e) => patch({ kbUser: e.target.value, kbDirty: true })}
          />
        </label>
        <label className="field" style={{ marginBottom: 0 }}>
          {vi.settings.connKbToken}
          <input
            type="password"
            placeholder={vi.settings.connKbTokenPh}
            value={d.kbToken}
            onChange={(e) => patch({ kbToken: e.target.value, kbDirty: true })}
          />
        </label>
      </section>
      <section className="settings-card">
        <div className="conn-head" style={{ marginBottom: 0 }}>
          <span>{vi.settings.connNotify}</span>
          {perm === "default" ? (
            <button type="button" className="btn ghost" onClick={() => void askNotif()}>
              {permLabel}
            </button>
          ) : (
            <span className={`conn-badge${perm === "granted" ? " ok" : ""}`}>{permLabel}</span>
          )}
        </div>
      </section>
    </div>
  );
}
