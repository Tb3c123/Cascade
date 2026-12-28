import { useCallback, useEffect, useState } from "react";
import { type AttachmentMeta, attachmentPath, fetchRoomImage } from "../api/roomAttachments";
import type { RoomTarget } from "../api/rooms";
import { Modal } from "../shared/Modal";

/** Một ảnh trong tin: phòng Host dùng cookie, phòng Peer tải bằng Bearer rồi tạo `blob:` URL. */
export function RoomImage({ room, image }: { room: RoomTarget; image: AttachmentMeta }) {
  const [blobUrl, setBlobUrl] = useState("");
  const [failed, setFailed] = useState(false);
  const [zoom, setZoom] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const close = useCallback(() => setZoom(false), []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `room` đổi tham chiếu mỗi lần vẽ, chỉ theo các trường.
  useEffect(() => {
    if (!room.hostUrl) return;
    let alive = true;
    let url = "";
    fetchRoomImage(room, image.id).then(
      (blob) => { if (alive) { url = URL.createObjectURL(blob); setBlobUrl(url); } },
      () => { if (alive) setFailed(true); },
    );
    return () => { alive = false; if (url) URL.revokeObjectURL(url); setBlobUrl(""); };
  }, [room.hostUrl, room.roomId, room.token, image.id, attempt]);
  const src = room.hostUrl ? blobUrl : attachmentPath(room, image.id);

  if (failed) return <button type="button" className="tm-img" onClick={() => { setFailed(false); setAttempt(attempt + 1); }}>Không tải được ảnh. Thử lại</button>;
  if (!src) return <span className="tm-img" role="status">Đang tải ảnh…</span>;
  return <>
    <button type="button" className="tm-img" aria-label="Phóng to ảnh đính kèm" onClick={() => setZoom(true)}>
      <img src={src} alt="Ảnh đính kèm" loading="lazy" onError={() => setFailed(true)} />
    </button>
    {zoom && (
      <Modal title="Ảnh đính kèm" wide onClose={close}>
        <img className="tm-zoom" src={src} alt="Ảnh đính kèm" />
      </Modal>
    )}
  </>;
}
