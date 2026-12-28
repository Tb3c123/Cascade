import { type ClipboardEvent, type DragEvent, useEffect, useRef, useState } from "react";
import { ApiError } from "../api/client";
import { IMAGE_TYPES, uploadRoomImage } from "../api/roomAttachments";
import type { RoomTarget } from "../api/rooms";
import { extractClipboardFiles } from "../composer/AttachmentBar";
import { compressImage } from "../composer/imageCompress";

export interface PickedImage { key: number; file: File; preview: string; id?: string }

const MAX_IMAGES = 4;
const MAX_BYTES = 5 * 1024 * 1024;

/** Ảnh chờ gửi của một ô soạn: chọn, dán, kéo thả; chỉ tải lên khi bấm Gửi. */
export function useRoomImages(enabled: boolean) {
  const list = useRef<PickedImage[]>([]);
  const nextKey = useRef(0);
  const [items, setItems] = useState<PickedImage[]>([]);
  const [error, setError] = useState("");
  const commit = (next: PickedImage[]) => { list.current = next; setItems(next); };
  useEffect(() => () => { for (const i of list.current) URL.revokeObjectURL(i.preview); }, []);

  const add = (files: File[]) => {
    const images = files.filter((f) => IMAGE_TYPES.includes(f.type));
    const free = MAX_IMAGES - list.current.length;
    setError(images.length < files.length ? "Chỉ nhận ảnh PNG, JPEG hoặc WebP." : images.length > free ? `Mỗi tin tối đa ${MAX_IMAGES} ảnh.` : "");
    commit([...list.current, ...images.slice(0, free).map((file) => ({ key: ++nextKey.current, file, preview: URL.createObjectURL(file) }))]);
  };
  const remove = (keys: number[]) => {
    for (const i of list.current) if (keys.includes(i.key)) URL.revokeObjectURL(i.preview);
    commit(list.current.filter((i) => !keys.includes(i.key)));
    setError("");
  };
  return {
    items, error, add, remove,
    /** Ảnh đã lên được giữ `id` để gửi lại không tải lần nữa khi lỗi mạng. */
    upload: async (room: RoomTarget) => {
      const batch = list.current;
      const ids: string[] = [];
      for (const item of batch) {
        if (!item.id) {
          const ready = await compressImage(item.file);
          if (ready.size > MAX_BYTES) throw new ApiError(413, "too_large", `Ảnh ${item.file.name} vượt 5 MB.`);
          item.id = (await uploadRoomImage(room, ready)).id;
        }
        ids.push(item.id);
      }
      return { ids, keys: batch.map((i) => i.key) };
    },
    paste: (e: ClipboardEvent<HTMLElement>) => {
      const files = enabled ? extractClipboardFiles(e).filter((f) => f.type.startsWith("image/")) : [];
      if (files.length) { e.preventDefault(); add(files); }
    },
    dragOver: (e: DragEvent) => { if (enabled && e.dataTransfer.types.includes("Files")) e.preventDefault(); },
    drop: (e: DragEvent) => {
      if (!enabled || e.dataTransfer.files.length === 0) return;
      e.preventDefault();
      add(Array.from(e.dataTransfer.files));
    },
  };
}
