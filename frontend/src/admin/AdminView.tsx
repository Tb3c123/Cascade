import { useState } from "react";
import type { ModelCatalog, OrchestratorSettings } from "../api";
import { KitPage } from "../kit/KitPage";
import { SharesPage } from "../overview/artifacts/SharesPage";
import { SchedulesPage } from "../overview/schedules/SchedulesPage";
import { SettingsPanel } from "../settings/SettingsPanel";
import { vi } from "../shared/vi";
import { StoragePage } from "../storage/StoragePage";
import { SecurityPage } from "./SecurityPage";
import "./admin.css";

const TABS = [["settings", "Cài đặt AI"], ["storage", "Hội thoại & Lưu trữ"], ["kit", "Nguồn kiến thức"], ["shares", "Link chia sẻ"], ["schedules", "Lịch chạy"], ["security", "Bảo mật"]] as const;
type AdminTab = (typeof TABS)[number][0];

interface Props {
  settings: OrchestratorSettings | null;
  models: ModelCatalog;
  onSaved: (next: OrchestratorSettings) => void;
  onModelsRefreshed: (next: ModelCatalog) => void;
  onOpenThread?: (threadId: string) => void;
  onClose: () => void;
}

/** Trang Quản trị toàn màn hình cạnh App Rail. Tab đã mở được giữ lại để không mất bản nháp. */
export function AdminView(p: Props) {
  const [tab, setTab] = useState<AdminTab>("settings");
  const [visited, setVisited] = useState<ReadonlySet<AdminTab>>(new Set<AdminTab>(["settings"]));
  const open = (next: AdminTab) => { setTab(next); setVisited((v) => new Set(v).add(next)); };
  const panel = (id: AdminTab) => {
    if (id === "storage") return <StoragePage />;
    if (id === "kit") return <KitPage />;
    if (id === "security") return <SecurityPage />;
    if (id === "shares") return <SharesPage />;
    if (id === "schedules") return <SchedulesPage onOpenThread={(tid) => { p.onOpenThread?.(tid); p.onClose(); }} />;
    if (!p.settings) return <p className="empty">{vi.app.loading}</p>;
    return <SettingsPanel settings={p.settings} models={p.models} onSaved={p.onSaved} onModelsRefreshed={p.onModelsRefreshed} />;
  };
  return (
    <section className="adm" aria-labelledby="adm-title">
      <header className="adm-head">
        <h1 id="adm-title">Quản trị hệ thống</h1>
        <div className="adm-tabs" role="tablist" aria-label="Mục quản trị">
          {TABS.map(([id, label]) => (
            <button key={id} type="button" role="tab" id={`adm-tab-${id}`} aria-selected={tab === id} aria-controls={`adm-panel-${id}`} onClick={() => open(id)}>{label}</button>
          ))}
        </div>
        <button type="button" className="btn ghost adm-back" onClick={p.onClose}>← Quay lại Chat</button>
      </header>
      {TABS.filter(([id]) => visited.has(id)).map(([id]) => (
        <div key={id} className="adm-panel" role="tabpanel" id={`adm-panel-${id}`} aria-labelledby={`adm-tab-${id}`} hidden={tab !== id}>{panel(id)}</div>
      ))}
    </section>
  );
}
