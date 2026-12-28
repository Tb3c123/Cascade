import { type FormEvent, useState } from "react";
import { type RoomChannelItem, type RoomTarget, createChannel, updateChannel } from "../api/rooms";
import { Modal } from "../shared/Modal";
import { TextField } from "./RoomFields";
import { channelLabel } from "./channelModel";
import { useAction } from "./useAction";

interface Props {
  room: RoomTarget;
  /** Có `channel` là sửa, không có là tạo mới. */
  channel?: RoomChannelItem;
  isDefault: boolean;
  onClose: () => void;
  onSaved: (channel: RoomChannelItem) => void;
}

/** Tạo, sửa hoặc lưu trữ kênh. Không có xóa: tin nhắn và bình luận luôn được giữ. */
export function ChannelModal({ room, channel, isDefault, onClose, onSaved }: Props) {
  const [name, setName] = useState(channel?.name ?? "");
  const [description, setDescription] = useState(channel?.description ?? "");
  const { busy, error, run } = useAction();
  const clean = name.trim().replace(/^(?:#\s*)+/, "");
  const archived = !!channel?.archived_at;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!clean) return;
    const req = { name: clean, description: description.trim() };
    void run(async () => onSaved(await (channel ? updateChannel(room, channel.id, req) : createChannel(room, req))));
  };
  const toggleArchive = () => {
    if (!channel) return;
    if (!archived && !window.confirm(`Lưu trữ kênh ${channelLabel(channel.name)}? Tin nhắn vẫn được giữ, kênh sẽ ẩn khỏi dải chip.`)) return;
    void run(async () => onSaved(await updateChannel(room, channel.id, { archived: !archived })));
  };

  return (
    <Modal title={channel ? `Sửa kênh ${channelLabel(channel.name)}` : "Kênh mới"} onClose={onClose}>
      <p>Kênh dùng chung thành viên, mã mời và Bảng việc của phòng.</p>
      <form className="tm-modal" onSubmit={submit}>
        <TextField label="Tên kênh" value={name} onChange={setName} placeholder="ui-ux" max={80} />
        <TextField label="Mô tả (không bắt buộc)" value={description} onChange={setDescription} placeholder="Chỉ bàn giao diện và mobile" max={200} required={false} />
        {error && <p role="alert" className="tm-error">{error}</p>}
        <button type="submit" className="btn primary" disabled={busy || !clean}>{channel ? "Lưu thay đổi" : "Tạo kênh"}</button>
        {channel && !isDefault && (
          <button type="button" className={`btn tm-outline tm-archive${archived ? "" : " tm-danger"}`} disabled={busy} onClick={toggleArchive}>
            {archived ? "Khôi phục kênh" : "Lưu trữ kênh"}
          </button>
        )}
        {channel && isDefault && <p className="tm-muted">Đây là kênh mặc định, không lưu trữ được.</p>}
      </form>
    </Modal>
  );
}
