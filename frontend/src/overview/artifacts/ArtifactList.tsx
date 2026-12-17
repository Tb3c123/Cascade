import type { ArtifactItem } from "../../api";
import { relTime } from "../../shared/format";

const ARTIFACT_GROUPS = ["Plan", "Report", "Design", "Docs"] as const;
function artifactGroup(a: ArtifactItem): (typeof ARTIFACT_GROUPS)[number] {
  const n = a.path.toUpperCase();
  if (a.kind === "design" || n.includes("DESIGN")) return "Design";
  if (n.includes("PLAN")) return "Plan";
  if (n.includes("REPORT") || n.includes("REVIEW")) return "Report";
  return "Docs";
}

const STATUS = {
  viewing: { label: "Đang xem", tone: "view" },
  writing: { label: "Đang viết", tone: "warn" },
  done: { label: "Đã xong", tone: "ok" },
} as const;

export interface ArtifactListProps {
  items: ArtifactItem[];
  viewing: string;
  onOpenDesign: () => void;
  onOpenFile: (path: string) => void;
}

export function ArtifactList({ items, viewing, onOpenDesign, onOpenFile }: ArtifactListProps) {
  const row = (a: ArtifactItem) => {
    const key = a.path === viewing ? "viewing" : a.status;
    const status = key ? STATUS[key] : null;
    return (
      <button
        key={a.path}
        type="button"
        className="ov-row"
        onClick={() => (a.kind === "design" ? onOpenDesign() : onOpenFile(a.path))}
      >
        <span>{a.name}</span>
        <span className="art-meta">
          {status && <span className={`art-status ${status.tone}`}>{status.label}</span>}
          {!!a.modified_at && <span className="num">{relTime(a.modified_at)}</span>}
        </span>
      </button>
    );
  };
  return (
    <div className="ov-sec">
      <div className="ov-sec-title">
        <span>Artifacts</span>
        <span className="ov-badge">{items.length}</span>
      </div>
      {items.length === 0 && <p className="ov-empty">Không có artifact.</p>}
      {ARTIFACT_GROUPS.map((g) => {
        const group = items.filter((a) => artifactGroup(a) === g);
        return group.length === 0 ? null : (
          <div key={g} className="ov-group">
            <div className="ov-group-title">{g}</div>
            {group.map(row)}
          </div>
        );
      })}
    </div>
  );
}
