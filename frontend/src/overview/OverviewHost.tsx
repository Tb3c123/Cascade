import { useEffect, useState } from "react";
import { type OverviewResp, type WorkerRunEntry, type WorkspaceInfo, getProjectOverview } from "../api";
import { KanboardDrawer } from "../topbar/KanboardDrawer";
import { DesignModal } from "./DesignModal";
import { OverviewDrawer } from "./OverviewDrawer";
import { ReviewDiffModal } from "./ReviewDiffModal";

export interface OverviewHostProps {
  open: boolean;
  workspaceId?: string | null;
  workspaces: WorkspaceInfo[];
  kanboardProjectId: number;
  workers: WorkerRunEntry[];
  onClose: () => void;
  onOpenFile: (path: string) => void;
  onInsertPrompt: (text: string) => void;
}

export function OverviewHost(p: OverviewHostProps) {
  const [overview, setOverview] = useState<OverviewResp | null>(null);
  const [designOpen, setDesignOpen] = useState(false);
  const [reviewOpen, setReviewOpen] = useState(false);
  const [kbOpen, setKbOpen] = useState(false);

  useEffect(() => {
    if (!p.open && !reviewOpen) return;
    void getProjectOverview(p.workspaceId)
      .then(setOverview)
      .catch(() => {});
  }, [p.open, reviewOpen, p.workspaceId]);

  return (
    <>
      <OverviewDrawer
        open={p.open}
        overview={overview}
        workers={p.workers}
        onClose={p.onClose}
        onOpenDesign={() => setDesignOpen(true)}
        onOpenReview={() => setReviewOpen(true)}
        onOpenKanboard={() => setKbOpen(true)}
        onOpenFile={p.onOpenFile}
      />
      <DesignModal
        open={designOpen}
        workspaceId={p.workspaceId}
        onClose={() => setDesignOpen(false)}
        onInsertPrompt={p.onInsertPrompt}
      />
      <ReviewDiffModal
        open={reviewOpen}
        changes={overview?.git_changes ?? []}
        diff={overview?.git_diff ?? ""}
        onClose={() => setReviewOpen(false)}
      />
      {kbOpen && (
        <KanboardDrawer
          projectId={p.kanboardProjectId}
          workspaces={p.workspaces}
          onClose={() => setKbOpen(false)}
          onInjectTask={p.onInsertPrompt}
        />
      )}
    </>
  );
}
