import { useEffect, useRef, useState } from "react";
import { type OverviewResp, type WorkerRunEntry, type WorkspaceInfo, getProjectOverview } from "../api";
import { IconX } from "../shared/icons";
import { CrewPane } from "./crew/CrewPane";
import { KanboardDrawer } from "../topbar/KanboardDrawer";
import { DesignPane } from "./design/DesignPane";
import { FilePane } from "./FilePane";
import { OverviewDrawer } from "./OverviewDrawer";
import { ReviewPane } from "./review/ReviewPane";
import { SchedulesPane } from "./schedules/SchedulesPane";

export type RightTab = "overview" | "design" | "review" | "kanboard" | "file" | "crew" | "schedules";

export interface OverviewHostProps {
  open: boolean;
  width: number;
  workspaceId?: string | null;
  threadId?: string | null;
  workspaces: WorkspaceInfo[];
  kanboardProjectId: number;
  workers: WorkerRunEntry[];
  running: boolean;
  externalFile?: { key: number; path: string } | null;
  /** Khác 0 và đổi giá trị thì mở tab Bàn tròn. */
  crewKey?: number;
  onResize: (w: number) => void;
  onClose: () => void;
  onInsertPrompt: (text: string) => void;
  onOpenSchedules: () => void;
  onOpenThread?: (id: string) => void;
}

// Khớp với clamp() trong layout.css.
const MIN_PANE = 260;
const MIN_CHAT = 360;

const LABELS: Record<RightTab, string> = {
  overview: "Overview",
  design: "Design",
  review: "Review",
  kanboard: "Kanboard",
  file: "File",
  crew: "Bàn tròn",
  schedules: "Lên kế hoạch",
};

// biome-ignore format: Keep OverviewHost compact within line cap.
export function OverviewHost(p: OverviewHostProps) {
  const [overview, setOverview] = useState<OverviewResp | null>(null);
  const [tabs, setTabs] = useState<RightTab[]>(["overview"]);
  const [active, setActive] = useState<RightTab>("overview");
  const [filePath, setFilePath] = useState("");
  const dragRef = useRef<{ x: number; w: number; max: number } | null>(null);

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

  // Đứng sau effect mở tệp: khi panel vừa được gắn, yêu cầu mở Bàn tròn phải thắng.
  useEffect(() => {
    if (!p.crewKey) return;
    setTabs((prev) => (prev.includes("crew") ? prev : [...prev, "crew"]));
    setActive("crew");
  }, [p.crewKey]);

  // Lượt bắt đầu hoặc kết thúc làm đổi tệp, nên đọc lại để trạng thái artifact và số dòng sửa không bị cũ.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `running` chỉ dùng để kích hoạt đọc lại.
  useEffect(() => {
    if (!p.open) return;
    void getProjectOverview(p.workspaceId).then(setOverview).catch(() => {});
  }, [p.open, p.workspaceId, p.running]);

  if (!p.open) return null;

  const startResize = (e: React.PointerEvent) => {
    e.preventDefault();
    const pane = e.currentTarget.parentElement;
    if (!pane) return;
    const chat = pane.parentElement?.querySelector(".main");
    const room = pane.getBoundingClientRect().right - (chat?.getBoundingClientRect().left ?? 0);
    // Iframe xem HTML nuốt sự kiện chuột: tắt chuột của nó trong lúc kéo và giữ con trỏ tại thanh kéo.
    pane.dataset.resizing = "";
    e.currentTarget.setPointerCapture(e.pointerId);
    dragRef.current = { x: e.clientX, w: pane.offsetWidth, max: Math.max(MIN_PANE, Math.round(room) - MIN_CHAT) };
  };
  const onDrag = (e: React.PointerEvent) => {
    const d = dragRef.current;
    if (d) p.onResize(Math.max(MIN_PANE, Math.min(d.max, Math.round(d.w + d.x - e.clientX))));
  };
  const endDrag = (e: React.PointerEvent) => {
    dragRef.current = null;
    delete e.currentTarget.parentElement?.dataset.resizing;
  };

  const toggleExpand = () => {
    const wide = Math.round(window.innerWidth * 0.52);
    p.onResize(p.width > 460 ? 380 : Math.max(480, wide));
  };

  return (
    <aside className="right-pane" aria-label="Overview">
      <div className="right-resizer" role="separator" tabIndex={0} aria-orientation="vertical" title="Kéo để mở rộng / thu nhỏ" onPointerDown={startResize} onPointerMove={onDrag} onPointerUp={endDrag} onLostPointerCapture={endDrag} />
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
        <OverviewDrawer overview={overview} workers={p.workers} viewing={tabs.includes("file") ? filePath : ""}
          onOpenDesign={() => openTab("design")} onOpenReview={() => openTab("review")}
          onOpenKanboard={() => openTab("kanboard")} onOpenCrew={() => openTab("crew")} onOpenSchedules={() => openTab("schedules")} onOpenFile={(fp) => { setFilePath(fp); openTab("file"); }} />
      )}
      {active === "design" && <DesignPane workspaceId={p.workspaceId} running={p.running} onInsertPrompt={p.onInsertPrompt} />}
      {active === "review" && <ReviewPane workspaceId={p.workspaceId} threadId={p.threadId} running={p.running} onInsertPrompt={p.onInsertPrompt} />}
      {active === "crew" && <CrewPane key={p.threadId ?? ""} threadId={p.threadId} running={p.running} />}
      {active === "schedules" && <SchedulesPane workspaceId={p.workspaceId} workspaces={p.workspaces} onExpand={p.onOpenSchedules} onOpenThread={p.onOpenThread} />}
      {active === "file" && filePath && <FilePane key={`${p.workspaceId}:${p.externalFile?.key}:${filePath}`} filePath={filePath} workspaceId={p.workspaceId} onAddComment={p.onInsertPrompt} onOpenFile={setFilePath} />}
      {active === "kanboard" && (
        <KanboardDrawer inline projectId={p.kanboardProjectId} workspaces={p.workspaces}
          onClose={() => closeTab("kanboard")} onInjectTask={p.onInsertPrompt} />
      )}
    </aside>
  );
}
