import { useState } from "react";
import { getKanboardTasks } from "../api/integrations/kanboard";
import { errorText } from "../api/rooms";
import type { KanboardBoardResp, KanboardTask } from "../api/types";
import { hasKanbanTask } from "./roomTools";

interface Props {
  projectId: number;
  tasks: { title: string; external_ref?: string }[];
  busy: boolean;
  onPick: (task: KanboardTask) => void;
}

/** Danh sách thẻ Kanboard của Project để tạo Issue. */
export function KanboardImportPicker({ projectId, tasks, busy, onPick }: Props) {
  const [board, setBoard] = useState<KanboardBoardResp | null>(null);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState("");

  const toggle = async () => {
    setOpen(!open);
    if (open) return;
    setBoard(null);
    setError("");
    try {
      const data = await getKanboardTasks(projectId);
      if (data.error || !data.configured) setError(data.error || "Kanboard chưa được cấu hình.");
      else setBoard(data);
    } catch (e) {
      setError(errorText(e));
    }
  };

  return (
    <div className="tm-picker">
      <button type="button" className="btn tm-outline" aria-expanded={open} onClick={() => void toggle()}>Kéo từ Kanboard</button>
      {open && error && <p role="alert" className="tm-error">{error}</p>}
      {open && !error && !board && <p role="status" className="tm-muted">Đang tải thẻ…</p>}
      {open && board && (
        <div className="tm-pick-list">
          {board.tasks.length === 0 && <p className="tm-muted">Project chưa có thẻ nào.</p>}
          {board.tasks.map((t) => {
            const added = hasKanbanTask(tasks, t.id);
            const column = board.columns.find((c) => c.id === t.column_id)?.title;
            return (
              <button type="button" key={t.id} className="tm-item" disabled={busy || added} onClick={() => onPick(t)}>
                #{t.id} {t.title}
                <small>{added ? "Đã có Issue" : column}</small>
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}
