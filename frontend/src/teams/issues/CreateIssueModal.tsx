import { type FormEvent, useState } from "react";
import { type IssuePriority, roomApi } from "../../api/roomIssues";
import type { RoomProject } from "../../api/roomProjects";
import type { RoomMember, RoomTarget, RoomWsEvent } from "../../api/rooms";
import { Modal } from "../../shared/Modal";
import { TextField } from "../RoomFields";
import { memberLabel } from "../pingModel";
import { useAction } from "../useAction";
import { PRIORITIES } from "./issueModel";

interface Props { room: RoomTarget; members: RoomMember[]; projects: RoomProject[]; apply: (ev: RoomWsEvent) => void; onClose: () => void }

export function CreateIssueModal({ room, members, projects, apply, onClose }: Props) {
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [priority, setPriority] = useState<IssuePriority>("medium");
  const [assignee, setAssignee] = useState("");
  const [projectId, setProjectId] = useState("");
  const { busy, error, run } = useAction();
  const activeProjects = projects.filter((p) => !p.archived_at);
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const ok = await run(async () => {
      const issue = await roomApi.createIssue(room, {
        title: title.trim(), description: description.trim(), priority, status: "todo",
        project_id: projectId || undefined,
        assignee_member_id: assignee || undefined, assignee_label: members.find((m) => m.id === assignee)?.display_name,
      });
      apply({ type: "issue_upserted", issue });
    });
    if (ok) onClose();
  };
  return (
    <Modal title="Tạo việc" onClose={onClose}>
      <form className="tm-modal" onSubmit={submit}>
        <TextField label="Tiêu đề" value={title} onChange={setTitle} max={300} />
        <label className="field">Mô tả
          <textarea rows={4} maxLength={20000} value={description} onChange={(e) => setDescription(e.target.value)} />
        </label>
        <label className="field">Ưu tiên
          <select value={priority} onChange={(e) => setPriority(e.target.value as IssuePriority)}>
            {PRIORITIES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
          </select>
        </label>
        {activeProjects.length > 0 && (
          <label className="field">Project trong phòng
            <select value={projectId} onChange={(e) => setProjectId(e.target.value)}>
              <option value="">Mặc định của phòng</option>
              {activeProjects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
            </select>
          </label>
        )}
        <label className="field">Gợi ý máy phụ trách (tùy chọn)
          <select value={assignee} onChange={(e) => setAssignee(e.target.value)}>
            <option value="">Máy nào rảnh tự nhận</option>
            {members.map((m) => <option key={m.id} value={m.id}>{memberLabel(m)}</option>)}
          </select>
        </label>
        {error && <p role="alert" className="tm-error">{error}</p>}
        <button type="submit" className="btn primary" disabled={busy || !title.trim()}>{busy ? "Đang tạo…" : "Tạo việc"}</button>
      </form>
    </Modal>
  );
}
