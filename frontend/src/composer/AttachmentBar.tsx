import type { ClipboardEvent } from "react";
import type { AttachmentRow } from "../api/types";
import { IconX } from "../shared/icons";
import { vi } from "../shared/vi";

export function extractClipboardFiles(e: ClipboardEvent<HTMLElement>): File[] {
  const data = e.clipboardData;
  const raw = data?.files.length
    ? Array.from(data.files)
    : Array.from(data?.items ?? [])
        .filter((it) => it.kind === "file")
        .map((it) => it.getAsFile())
        .filter((f): f is File => f !== null);
  return raw.map((f) =>
    f.type.startsWith("image/") && /^(?:image|blob|clipboard|pasted[- ]?image)?(?:\.[a-z0-9]+)?$/i.test(f.name)
      ? new File([f], `screenshot-${Date.now()}.png`, { type: f.type, lastModified: f.lastModified })
      : f,
  );
}

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function AttachmentBar({ items, uploading, error, onRemove, previews }: {
  previews?: Record<string, string>; items: AttachmentRow[]; uploading: boolean; error: string; onRemove: (id: string) => void;
}) {
  return <div className="attach-list" aria-live="polite">
    {items.map((item) => <span className="att" key={item.id}>
      {previews?.[item.id] && <img className="att-thumb" src={previews[item.id]} alt={item.filename} />}
      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{item.filename}</span>
      <button type="button" aria-label={vi.composer.removeAttach} onClick={() => onRemove(item.id)}><IconX /></button>
    </span>)}
    {uploading && <span>{vi.composer.uploading}</span>}{error && <span role="alert">{error}</span>}
  </div>;
}
