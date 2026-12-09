import type { WorkspaceInfo } from "../api/types";
import { vi } from "../shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function EmptyState({ workspaces, selectedWorkspaceId, onSelectWorkspace }: {
  workspaces: WorkspaceInfo[]; selectedWorkspaceId: string | null; onSelectWorkspace: (id: string | null) => void;
}) {
  return <div className="chat" style={{ display: "grid", placeItems: "center" }}>
    <div className="chat-col" style={{ textAlign: "center" }}><h2>{vi.chat.emptyTitle}</h2>
      <p>{vi.chat.emptyDesc}</p><div style={{ display: "flex", flexWrap: "wrap", justifyContent: "center", gap: 8 }}>
        {[{ id: null, name: vi.app.free }, ...workspaces].map((ws) =>
          <button type="button" className="ctx-chip" key={ws.id ?? "free"} aria-pressed={selectedWorkspaceId === ws.id}
            onClick={() => onSelectWorkspace(ws.id)}>{ws.name}</button>)}
      </div>
    </div>
  </div>;
}
