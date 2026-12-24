import { uploadAttachment } from "../api";
import type { AttachmentRow } from "../api/types";
import { compressImage } from "./imageCompress";

export interface PendingUpload {
  tempId: string;
  filename: string;
  previewUrl?: string;
  progress: number;
}

const CONCURRENCY = 3;

/** Nén và tải lên song song tối đa 3 tệp, trả thumbnail + tiến độ ngay từ đầu. */
export async function runUploadQueue(
  files: File[],
  threadId: string,
  cb: {
    onPendingChange: (list: PendingUpload[]) => void;
    onDone: (item: AttachmentRow, previewUrl?: string) => void;
  },
): Promise<void> {
  const entries = files.map((file, i) => ({
    file,
    pending: {
      tempId: `up_${Date.now()}_${i}`,
      filename: file.name,
      previewUrl: file.type.startsWith("image/") ? URL.createObjectURL(file) : undefined,
      progress: 0,
    } satisfies PendingUpload,
  }));
  let current = entries.map((e) => e.pending);
  const emit = () => cb.onPendingChange([...current]);
  emit();

  let cursor = 0;
  const worker = async () => {
    while (cursor < entries.length) {
      const idx = cursor++;
      const { file, pending } = entries[idx];
      const ready = await compressImage(file);
      const item = await uploadAttachment(threadId, ready, (pct) => {
        current = current.map((p) => (p.tempId === pending.tempId ? { ...p, progress: pct } : p));
        emit();
      });
      current = current.filter((p) => p.tempId !== pending.tempId);
      emit();
      cb.onDone(item, pending.previewUrl);
    }
  };
  await Promise.all(Array.from({ length: Math.min(CONCURRENCY, entries.length) }, worker));
}
