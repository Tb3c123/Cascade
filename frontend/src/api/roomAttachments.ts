// Ảnh đính kèm Teams Chat: tải lên byte thô, tải về kèm header xác thực (không gắn token lên URL).
import { apiFetch } from "./client";
import { type RoomTarget, peerFetch } from "./rooms";

export interface AttachmentMeta { id: string; media_type: string; size_bytes: number }

export const IMAGE_TYPES = ["image/png", "image/jpeg", "image/webp"];
const enc = encodeURIComponent;

/** Chỉ dùng thẳng làm `src` cho phòng của máy này (xác thực bằng cookie). */
export const attachmentPath = (t: RoomTarget, aid: string) => `/api/rooms/${enc(t.roomId)}/attachments/${enc(aid)}`;

export async function uploadRoomImage(t: RoomTarget, blob: Blob): Promise<AttachmentMeta> {
  // Phòng của máy này dùng client chung để có CSRF.
  if (!t.hostUrl) {
    return apiFetch<AttachmentMeta>(`/api/rooms/${enc(t.roomId)}/attachments`, { method: "POST", headers: { "Content-Type": blob.type }, body: blob });
  }
  return (await peerFetch(t, "/attachments", "POST", blob)).json();
}

export async function fetchRoomImage(t: RoomTarget, aid: string): Promise<Blob> {
  const blob = await (await peerFetch(t, `/attachments/${enc(aid)}`, "GET")).blob();
  // Máy Host là máy khác: không để `blob:` URL (cùng origin) mang loại chạy được như HTML/SVG.
  return IMAGE_TYPES.includes(blob.type) ? blob : new Blob([blob], { type: "application/octet-stream" });
}
