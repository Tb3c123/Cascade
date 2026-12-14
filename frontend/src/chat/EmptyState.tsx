import type { WorkspaceInfo } from "../api/types";
import { vi } from "../shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function EmptyState({ workspaces, selectedWorkspaceId, onSelectWorkspace }: {
  workspaces: WorkspaceInfo[]; selectedWorkspaceId: string | null; onSelectWorkspace: (id: string | null) => void;
}) {
  const selectedWs = workspaces.find((w) => w.id === selectedWorkspaceId);
  return <div className="chat" style={{ display: "grid", placeItems: "center" }}>
    <div className="chat-col" style={{ textAlign: "center", display: "grid", justifyItems: "center", gap: 12 }}>
      <img src="/icon.svg" alt="OmniChat" width={48} height={48} style={{ margin: "0 auto 12px", borderRadius: 14 }} />
      <h2 style={{ margin: 0, fontSize: "clamp(1.25rem, 2.5vw, 1.6rem)", fontWeight: 600 }}>
        {selectedWs ? `Dự án: ${selectedWs.name}` : "Xin chào! Bạn muốn làm gì tiếp theo?"}
      </h2>
      <p style={{ margin: 0, color: "var(--text-2)" }}>{vi.chat.emptyDesc}</p>
      <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "center", gap: 8, marginTop: 4 }}>
        {[{ id: null, name: vi.app.free }, ...workspaces].map((ws) =>
          <button type="button" className="ctx-chip" key={ws.id ?? "free"} aria-pressed={selectedWorkspaceId === ws.id}
            onClick={() => onSelectWorkspace(ws.id)}>{ws.name}</button>)}
      </div>
    </div>
  </div>;
}
