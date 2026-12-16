import { useEffect, useRef, useState } from "react";
import { type OverviewResp, type WorkerRunEntry, type WorkspaceInfo, getProjectOverview } from "../api";
import { IconX } from "../shared/icons";
import { KanboardDrawer } from "../topbar/KanboardDrawer";
import { DesignPane } from "./DesignPane";
import { FilePane } from "./FilePane";
import { OverviewDrawer } from "./OverviewDrawer";
import { ReviewPane } from "./ReviewPane";

export type RightTab = "overview" | "design" | "review" | "kanboard" | "file";

export interface OverviewHostProps {
  open: boolean;
  width: number;
  workspaceId?: string | null;
  workspaces: WorkspaceInfo[];
  kanboardProjectId: number;
  workers: WorkerRunEntry[];
  externalFile?: { key: number; path: string } | null;
  onResize: (w: number) => void;
  onClose: () => void;
  onInsertPrompt: (text: string) => void;
}

const LABELS: Record<RightTab, string> = {
  overview: "Overview",
  design: "Design",
  review: "Review",
  kanboard: "Kanboard",
  file: "File",
};

// biome-ignore format: Keep OverviewHost compact within line cap.
export function OverviewHost(p: OverviewHostProps) {
  const [overview, setOverview] = useState<OverviewResp | null>(null);
  const [tabs, setTabs] = useState<RightTab[]>(["overview"]);
  const [active, setActive] = useState<RightTab>("overview");
  const [filePath, setFilePath] = useState("");
  const dragRef = useRef<{ x: number; w: number } | null>(null);

  const openTab = (t: RightTab) => {
    setTabs((prev) => (prev.includes(t) ? prev : [...prev, t]));
    setActive(t);
  };
  const closeTab = (t: RightTab) => {
    setTabs((prev) => {
      const next = prev.filter((x) => x !== t);
      if (active === t) setActive(next[next.length - 1] ?? "overview");
      return next.length ? next : ["overview"];
    });
  };

  useEffect(() => {
    if (!p.externalFile?.path) return;
    setFilePath(p.externalFile.path);
    setTabs((prev) => (prev.includes("file") ? prev : [...prev, "file"]));
    setActive("file");
  }, [p.externalFile]);

  useEffect(() => {
    if (!p.open) return;
    void getProjectOverview(p.workspaceId).then(setOverview).catch(() => {});
  }, [p.open, p.workspaceId]);

  if (!p.open) return null;

  const startResize = (e: React.PointerEvent) => {
    e.preventDefault();
    dragRef.current = { x: e.clientX, w: p.width };
    const onMove = (ev: PointerEvent) => {
      if (!dragRef.current) return;
      const next = Math.max(260, Math.min(Math.round(window.innerWidth * 0.7), dragRef.current.w + (dragRef.current.x - ev.clientX)));
      p.onResize(next);
    };
    const onUp = () => {
      dragRef.current = null;
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const toggleExpand = () => {
    const wide = Math.round(window.innerWidth * 0.52);
    p.onResize(p.width > 460 ? 380 : Math.max(480, wide));
  };

  return (
    <aside className="right-pane" aria-label="Overview">
      <div className="right-resizer" role="separator" tabIndex={0} aria-orientation="vertical" title="Kéo để mở rộng / thu nhỏ" onPointerDown={startResize} />
      <div className="right-tabs">
        <div className="right-tab-list" role="tablist">
          {tabs.map((t) => (
            <div key={t} className={`right-tab${active === t ? " active" : ""}`}>
              <button type="button" role="tab" aria-selected={active === t} onClick={() => setActive(t)}>
                {t === "file" && filePath ? filePath.split("/").pop() : LABELS[t]}
              </button>
              {t !== "overview" && (
                <button type="button" className="right-tab-x" aria-label={`Đóng ${LABELS[t]}`} onClick={() => closeTab(t)}>×</button>
              )}
            </div>
          ))}
        </div>
        <button type="button" className="btn icon ghost" title={p.width > 460 ? "Thu nhỏ" : "Mở rộng"} onClick={toggleExpand}>↔</button>
        <button type="button" className="btn icon ghost" aria-label="Đóng Overview" onClick={p.onClose}><IconX /></button>
      </div>
      {active === "overview" && (
        <OverviewDrawer overview={overview} workers={p.workers}
          onOpenDesign={() => openTab("design")} onOpenReview={() => openTab("review")}
          onOpenKanboard={() => openTab("kanboard")} onOpenFile={(fp) => { setFilePath(fp); openTab("file"); }} />
      )}
      {active === "design" && <DesignPane workspaceId={p.workspaceId} onInsertPrompt={p.onInsertPrompt} />}
      {active === "review" && <ReviewPane changes={overview?.git_changes ?? []} diff={overview?.git_diff ?? ""} />}
      {active === "file" && filePath && <FilePane key={`${p.workspaceId}:${filePath}`} filePath={filePath} workspaceId={p.workspaceId} onAddComment={p.onInsertPrompt} onOpenFile={setFilePath} />}
      {active === "kanboard" && (
        <KanboardDrawer inline projectId={p.kanboardProjectId} workspaces={p.workspaces}
          onClose={() => closeTab("kanboard")} onInjectTask={p.onInsertPrompt} />
      )}
    </aside>
  );
}
