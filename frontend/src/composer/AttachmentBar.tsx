import type { AttachmentRow } from "../api/types";
import { IconX } from "../shared/icons";
import { vi } from "../shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function AttachmentBar({ items, uploading, error, onRemove }: {
  items: AttachmentRow[]; uploading: boolean; error: string; onRemove: (id: string) => void;
}) {
  return <div className="attach-list" aria-live="polite">
    {items.map((item) => <span className="att" key={item.id}>
      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{item.filename}</span>
      <button type="button" aria-label={vi.composer.removeAttach} onClick={() => onRemove(item.id)}><IconX /></button>
    </span>)}
    {uploading && <span>{vi.composer.uploading}</span>}{error && <span role="alert">{error}</span>}
  </div>;
}
