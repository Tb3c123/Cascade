import { type FormEvent, useState } from "react";
import { createRoom, errorText } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { Modal } from "../shared/Modal";
import { ProjectField, TextField } from "./RoomFields";

export function CreateRoomModal({ workspaces, initialWorkspaceId, onClose, onDone }: { workspaces: WorkspaceInfo[]; initialWorkspaceId?: string; onClose: () => void; onDone: (roomId: string) => void }) {
  const preset = workspaces.find((w) => w.id === initialWorkspaceId);
  const [workspace, setWorkspace] = useState(preset?.id ?? "");
  const [name, setName] = useState(preset?.name.slice(0, 80) ?? "");
  const [host, setHost] = useState("");
  const [device, setDevice] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    setBusy(true);
    try {
      const snap = await createRoom({ name: name.trim(), workspace_id: workspace || undefined, host_name: host.trim() || undefined, device_label: device.trim() || undefined });
      onDone(snap.room.id);
    } catch (err) {
      setError(errorText(err));
      setBusy(false);
    }
  };
  return (
    <Modal title="Tạo Room làm Host" onClose={onClose}>
      <p>Thành viên chỉ thấy tin nhắn và Issue của phòng, không truy cập được ổ đĩa máy này.</p>
      <form className="tm-modal" onSubmit={submit}>
        <ProjectField label="Project" workspaces={workspaces} value={workspace}
          onChange={(id) => { setWorkspace(id); if (!name) setName(workspaces.find((w) => w.id === id)?.name ?? ""); }} />
        <TextField label="Tên phòng" value={name} onChange={setName} max={80} />
        <TextField label="Tên hiển thị của bạn" value={host} onChange={setHost} placeholder="Lead" required={false} />
        <TextField label="Nhãn máy / CLI" value={device} onChange={setDevice} placeholder="NAS · claude" required={false} />
        {error && <p role="alert" className="tm-error">{error}</p>}
        <button type="submit" className="btn primary" disabled={busy || !name.trim()}>{busy ? "Đang tạo…" : "Tạo Room"}</button>
      </form>
    </Modal>
  );
}
