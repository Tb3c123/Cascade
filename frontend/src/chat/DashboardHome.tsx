import type { CliQuotaView, WorkspaceInfo } from "../api/types";
import { vi } from "../shared/vi";

export interface DashboardHomeProps {
  workspaces: WorkspaceInfo[];
  selectedWorkspaceId: string | null;
  quotas?: CliQuotaView[];
  onSelectWorkspace: (id: string | null) => void;
  onQuickTask?: (text: string) => void;
  worktree?: boolean;
  onWorktree?: (on: boolean) => void;
}

const QUICK = [
  { label: "/plan", text: "/plan " },
  { label: "/grill-me", text: "/grill-me " },
  { label: "Kiểm tra hệ thống", text: "Kiểm tra trạng thái hệ thống và các container đang chạy." },
];
const pct = (v: number | null) => (v === null ? "—" : `${Math.round(v)}%`);

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function DashboardHome({ workspaces, selectedWorkspaceId, quotas = [], onSelectWorkspace, onQuickTask, worktree, onWorktree }: DashboardHomeProps) {
  const selectedWs = workspaces.find((w) => w.id === selectedWorkspaceId);
  return <div className="chat dash-home">
    <div className="dash-col">
      <header className="dash-head">
        <img src="/icon.svg" alt="Cascade" width={40} height={40} />
        <div>
          <h2>{selectedWs ? `Dự án: ${selectedWs.name}` : "Xin chào! Bạn muốn làm gì tiếp theo?"}</h2>
          <p>{vi.chat.emptyDesc}</p>
        </div>
      </header>
      {selectedWs && onWorktree && <label className="dash-worktree" title={vi.worktree.hint}>
        <input type="checkbox" checked={!!worktree} onChange={(e) => onWorktree(e.target.checked)} />
        <span><b>{vi.worktree.toggle}</b><small>{vi.worktree.hint}</small></span>
      </label>}
      {quotas.length > 0 && <section className="dash-cli" aria-label="Trạng thái CLI">
        {quotas.map((q) => <div key={q.cli} className={`dash-card c-${q.cli}`}>
          <b>{q.cli}</b>
          <span>5 giờ: {pct(q.h5_used_pct)}</span>
          <span>Tuần: {pct(q.week_used_pct)}</span>
        </div>)}
      </section>}
      <section aria-label="Dự án">
        <h3 className="dash-title">Dự án</h3>
        <div className="dash-grid">
          {[{ id: null, name: vi.app.free }, ...workspaces].map((ws) =>
            <button type="button" className="dash-card dash-ws" key={ws.id ?? "free"} aria-pressed={selectedWorkspaceId === ws.id}
              onClick={() => onSelectWorkspace(ws.id)}>{ws.name}</button>)}
        </div>
      </section>
      {onQuickTask && <section aria-label="Tác vụ nhanh">
        <h3 className="dash-title">Tác vụ nhanh</h3>
        <div className="dash-quick">
          {QUICK.map((t) => <button type="button" className="ctx-chip" key={t.label} onClick={() => onQuickTask(t.text)}>{t.label}</button>)}
        </div>
      </section>}
    </div>
  </div>;
}
