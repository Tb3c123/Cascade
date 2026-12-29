import { type ReactNode, useEffect, useState } from "react";
import { listWorkspaces } from "../api/workspace";
import type { WorkspaceInfo } from "../api/types";
import { ProjectMcpList } from "./ProjectMcpList";
import { projectMcpVi as t } from "./projectText";
import "./mcp-project.css";

/** Thanh chọn phạm vi ở đầu tab MCP: "Toàn cục" hiện `children`, chọn dự án thì hiện ghi đè riêng. */
export function ProjectMcpPanel({ children }: { children: ReactNode }) {
  const [workspaces, setWorkspaces] = useState<WorkspaceInfo[]>([]);
  const [failed, setFailed] = useState(false);
  const [wsId, setWsId] = useState("");
  useEffect(() => {
    listWorkspaces().then(setWorkspaces, () => setFailed(true));
  }, []);
  return (
    <div className="mcpp">
      <label className="mcpp-scope">
        <span>{t.scope}</span>
        <select value={wsId} onChange={(e) => setWsId(e.target.value)}>
          <option value="">{t.global}</option>
          {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
        </select>
      </label>
      {failed && <p className="cb-warn" role="alert">{t.workspacesFailed}</p>}
      {wsId ? (
        <div className="mcp-tab">
          <p className="mcpp-banner" role="note">{t.banner}</p>
          <ProjectMcpList key={wsId} wsId={wsId} />
        </div>
      ) : children}
    </div>
  );
}
