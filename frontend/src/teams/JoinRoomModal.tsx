import { type FormEvent, useCallback, useRef, useState } from "react";
import { type TeamRoom, errorText, joinRoom, parseRoomUrl, saveJoined } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { Modal } from "../shared/Modal";
import { CloneProject } from "./CloneProject";
import { ProjectField, TextField } from "./RoomFields";

export function JoinRoomModal({ workspaces, onClose, onDone }: { workspaces: WorkspaceInfo[]; onClose: () => void; onDone: (joinedId: string) => void }) {
  const [address, setAddress] = useState("");
  const [code, setCode] = useState("");
  const [display, setDisplay] = useState("");
  const [device, setDevice] = useState("");
  const [workspace, setWorkspace] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  // Mã mời chỉ đổi được một lần lấy token: giữ lại để bấm lại không tạo thành viên trùng.
  const [pending, setPending] = useState<Parameters<typeof saveJoined>[0] | null>(null);
  const [git, setGit] = useState<TeamRoom | null>(null);
  // Bước 2: đã vào phòng, mời clone kho mặc định. Đóng kiểu nào cũng vào phòng.
  const [step2, setStep2] = useState<{ id: string; hostUrl: string; room: TeamRoom } | null>(null);
  const done = useRef({ onDone, id: "" });
  done.current = { onDone, id: step2?.id ?? "" };
  const finish = useCallback(() => done.current.onDone(done.current.id), []);

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (busy) return;
    const room = parseRoomUrl(address);
    if (!room) return setError("Địa chỉ Room chưa đúng. Ví dụ: https://cascade.example.com/room/rm_8f3a");
    setBusy(true);
    setError("");
    try {
      let row = pending;
      let info = git;
      if (!row || row.host_url !== room.hostUrl || row.room_id !== room.roomId) {
        const res = await joinRoom({ ...room, token: "" }, { invite_code: code.trim(), display_name: display.trim(), device_label: device.trim() });
        row = { host_url: room.hostUrl, room_id: room.roomId, room_name: res.snapshot.room.name, member_id: res.member_id, peer_token: res.peer_token, display_name: display.trim(), device_label: device.trim() };
        setPending(row);
        info = res.snapshot.room;
        setGit(info);
      }
      const { id } = await saveJoined({ ...row, local_workspace_id: workspace || undefined });
      if (workspace || !info?.git_repo_url) return onDone(id);
      setStep2({ id, hostUrl: row.host_url, room: info });
    } catch (err) {
      setError(errorText(err));
      setBusy(false);
    }
  };
  if (step2) {
    return (
      <Modal title={`Đã vào phòng “${step2.room.name}”`} onClose={finish}>
        <p>Tạo Dự án cục bộ từ kho mã của phòng để máy này nhận việc. Có thể làm sau ở tab Máy & Git.</p>
        <div className="tm-modal">
          <CloneProject hostUrl={step2.hostUrl} roomId={step2.room.id} url={step2.room.git_repo_url ?? ""} branch={step2.room.git_base_branch ?? ""} />
          <button type="button" className="btn tm-outline" onClick={finish}>Vào phòng</button>
        </div>
      </Modal>
    );
  }
  return (
    <Modal title="Tham gia Teams Room" onClose={onClose}>
      <p>AI và mã nguồn vẫn chạy trên máy của bạn; chỉ đồng bộ tin nhắn, việc và báo cáo với Host.</p>
      <form className="tm-modal" onSubmit={submit}>
        <TextField label="Địa chỉ Room của Lead" value={address} onChange={setAddress} max={600} placeholder="https://cascade.example.com/room/rm_8f3a" />
        <TextField label="Mã mời" value={code} onChange={setCode} max={40} placeholder="TEAM-XXXX-XXXX" />
        <TextField label="Tên hiển thị" value={display} onChange={setDisplay} />
        <TextField label="Nhãn máy / CLI" value={device} onChange={setDevice} placeholder="Mac · codex" />
        <ProjectField label="Project trên máy bạn (tuỳ chọn)" workspaces={workspaces} value={workspace} onChange={setWorkspace} />
        {error && <p role="alert" className="tm-error">{error}</p>}
        <button type="submit" className="btn primary" disabled={busy}>{busy ? "Đang kết nối…" : "Kết nối vào Room"}</button>
      </form>
    </Modal>
  );
}
