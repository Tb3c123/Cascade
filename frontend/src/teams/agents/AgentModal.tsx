import { type FormEvent, useState } from "react";
import { type AgentLocal, type TeamAgent, roomApi } from "../../api/roomIssues";
import type { RoomTarget } from "../../api/rooms";
import type { WorkspaceInfo } from "../../api/types";
import { Modal } from "../../shared/Modal";
import { ProjectField, TextField } from "../RoomFields";
import { useAction } from "../useAction";
import { AgentFields } from "./AgentFields";
import { applyAutoClaim } from "./agentRules";

const BLANK: AgentLocal = { workspace_id: "", cli: "claude", tier: "balanced", execution_mode: "auto", instructions: "", skills: [], auto_claim: false, daily_limit: 20 };

interface Props { room: RoomTarget; agent: TeamAgent | null; workspaces: WorkspaceInfo[]; defaultWorkspaceId: string; onClose: () => void; onSaved: (agent: TeamAgent) => void }

export function AgentModal({ room, agent, workspaces, defaultWorkspaceId, onClose, onSaved }: Props) {
  const [name, setName] = useState(agent?.name ?? "");
  const [role, setRole] = useState(agent?.role ?? "dev");
  const [enabled, setEnabled] = useState(agent?.enabled ?? true);
  const [local, setLocal] = useState<AgentLocal>(agent?.local ?? { ...BLANK, workspace_id: defaultWorkspaceId });
  const { busy, error, run } = useAction();
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    await run(async () => {
      const req = { name: name.trim(), role: role.trim(), enabled, local: applyAutoClaim(local) };
      onSaved(await (agent ? roomApi.updateAgent(room, agent.id, req) : roomApi.createAgent(room, req)));
    });
  };
  return (
    <Modal title={agent ? "Sửa Agent" : "Tạo Agent"} onClose={onClose}>
      <form className="tm-modal" onSubmit={submit}>
        <TextField label="Tên Agent" value={name} onChange={setName} />
        <TextField label="Vai trò" value={role} onChange={setRole} />
        <ProjectField label="Project cục bộ" workspaces={workspaces} value={local.workspace_id} onChange={(workspace_id) => setLocal({ ...local, workspace_id })} />
        <AgentFields local={local} onChange={setLocal} />
        <label className="tm-check"><input type="checkbox" checked={enabled} onChange={(e) => setEnabled(e.target.checked)} /> Cho phép nhận việc</label>
        {error && <p role="alert" className="tm-error">{error}</p>}
        <button type="submit" className="btn primary" disabled={busy || !name.trim()}>{busy ? "Đang lưu…" : "Lưu Agent"}</button>
      </form>
    </Modal>
  );
}
