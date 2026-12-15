import type { OverviewResp, WorkerRunEntry } from "../api";

export interface OverviewDrawerProps {
  overview: OverviewResp | null;
  workers: WorkerRunEntry[];
  onOpenDesign: () => void;
  onOpenReview: () => void;
  onOpenKanboard: () => void;
  onOpenFile: (path: string) => void;
}

export function OverviewDrawer({
  overview,
  workers,
  onOpenDesign,
  onOpenReview,
  onOpenKanboard,
  onOpenFile,
}: OverviewDrawerProps) {
  const changes = overview?.git_changes ?? [];
  const artifacts = overview?.artifacts ?? [];
  const files = overview?.files ?? [];

  return (
    <div className="rp-scroll">
      <nav className="ov-nav">
        <button type="button" className="ov-row" onClick={onOpenDesign}>
          <span>Design / Stitch</span>
          <span className="ov-badge">{overview?.stitch_link?.stitch_project_id ? "Linked" : "View"}</span>
        </button>
        <button type="button" className="ov-row" onClick={onOpenReview}>
          <span>Review</span>
          <span style={{ display: "inline-flex", gap: 4, alignItems: "center" }}>
            {overview?.git_stats && (overview.git_stats.added > 0 || overview.git_stats.deleted > 0) && (
              <>
                <span className="ov-stat-add">+{overview.git_stats.added}</span>
                <span className="ov-stat-del">-{overview.git_stats.deleted}</span>
              </>
            )}
            <span className="ov-badge">{changes.length}</span>
          </span>
        </button>
        <button type="button" className="ov-row" onClick={onOpenKanboard}>
          <span>Kanboard</span>
          <span className="ov-badge">Board</span>
        </button>
      </nav>
      <div className="ov-sec">
        <div className="ov-sec-title">
          <span>Subagents</span>
          <span className="ov-badge">{workers.length}</span>
        </div>
        {workers.length === 0 ? (
          <p className="ov-empty">Chưa có worker phụ chạy trong phiên.</p>
        ) : (
          workers.map((w) => (
            <div key={w.worker_id} className="ov-row" style={{ cursor: "default" }}>
              <span>
                {w.cli} · {w.role}
              </span>
              <span className="ov-badge">{w.status}</span>
            </div>
          ))
        )}
      </div>
      <div className="ov-sec">
        <div className="ov-sec-title">
          <span>Artifacts</span>
          <span className="ov-badge">{artifacts.length}</span>
        </div>
        {artifacts.length === 0 ? (
          <p className="ov-empty">Không có artifact.</p>
        ) : (
          artifacts.map((a) => (
            <button
              key={a.path}
              type="button"
              className="ov-row"
              onClick={() => (a.kind === "design" ? onOpenDesign() : onOpenFile(a.path))}
            >
              <span>{a.name}</span>
            </button>
          ))
        )}
      </div>
      <div className="ov-sec">
        <div className="ov-sec-title">
          <span>Files</span>
          <span className="ov-badge">{files.length}</span>
        </div>
        {files.slice(0, 14).map((f) => (
          <button
            key={f.path}
            type="button"
            className="ov-row"
            disabled={f.is_dir}
            onClick={() => !f.is_dir && onOpenFile(f.path)}
          >
            <span>{f.is_dir ? `📁 ${f.name}` : f.name}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
