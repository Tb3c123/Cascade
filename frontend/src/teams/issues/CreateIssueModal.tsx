import { type FormEvent, useState } from "react";
import { type IssuePriority, roomApi } from "../../api/roomIssues";
import type { RoomTarget, RoomWsEvent } from "../../api/rooms";
import { Modal } from "../../shared/Modal";
import { TextField } from "../RoomFields";
import { useAction } from "../useAction";
import { PRIORITIES } from "./issueModel";

export function CreateIssueModal({ room, apply, onClose }: { room: RoomTarget; apply: (ev: RoomWsEvent) => void; onClose: () => void }) {
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [priority, setPriority] = useState<IssuePriority>("medium");
  const { busy, error, run } = useAction();
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    const ok = await run(async () => {
      const issue = await roomApi.createIssue(room, { title: title.trim(), description: description.trim(), priority, status: "todo" });
      apply({ type: "issue_upserted", issue });
    });
    if (ok) onClose();
  };
  return (
    <Modal title="Tạo Issue" onClose={onClose}>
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
        {error && <p role="alert" className="tm-error">{error}</p>}
        <button type="submit" className="btn primary" disabled={busy || !title.trim()}>{busy ? "Đang tạo…" : "Tạo Issue"}</button>
      </form>
    </Modal>
  );
}
