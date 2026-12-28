import { useEffect, useRef, useState } from "react";
import { IMAGE_TYPES } from "../api/roomAttachments";
import { ProjectReportPicker } from "./ProjectReportPicker";

export interface PickedReport { url: string; branch: string; title: string }

interface Props {
  workspaceId?: string | null;
  disabled: boolean;
  /** Không truyền thì ẩn mục ảnh (Host bản cũ, hoặc ô bình luận). */
  onFiles?: (files: File[]) => void;
  onBusy: (busy: boolean) => void;
  onReport: (report: PickedReport) => void;
}

/** Nút `+` gọn: ảnh chụp màn hình và báo cáo HTML của Project. */
export function ComposerMenu({ workspaceId, disabled, onFiles, onBusy, onReport }: Props) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (!open) return;
    const outside = (e: PointerEvent) => { if (!root.current?.contains(e.target as Node)) setOpen(false); };
    const onEsc = (e: KeyboardEvent) => { if (e.key === "Escape") setOpen(false); };
    document.addEventListener("pointerdown", outside);
    document.addEventListener("keydown", onEsc);
    return () => { document.removeEventListener("pointerdown", outside); document.removeEventListener("keydown", onEsc); };
  }, [open]);
  if (!onFiles && !workspaceId) return null;

  return (
    <div className="tm-plus" ref={root}>
      <button type="button" className="btn tm-tool" aria-label="Đính kèm" title="Đính kèm" aria-expanded={open} disabled={disabled} onClick={() => setOpen(!open)}>+</button>
      {onFiles && (
        <input ref={input} type="file" hidden multiple accept={IMAGE_TYPES.join(",")}
          onChange={(e) => { onFiles(Array.from(e.target.files ?? [])); e.target.value = ""; }} />
      )}
      {open && (
        <div className="tm-pop">
          {onFiles && <button type="button" className="tm-item" onClick={() => { setOpen(false); input.current?.click(); }}>Ảnh chụp màn hình</button>}
          {workspaceId && (
            <ProjectReportPicker workspaceId={workspaceId} onBusy={onBusy}
              onPick={(url, branch, title) => { onReport({ url, branch, title }); setOpen(false); }} />
          )}
        </div>
      )}
    </div>
  );
}
