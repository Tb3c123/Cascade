import { useState } from "react";
import { searchWorkspaceFiles } from "../api/integrations/files";
import { createShare } from "../api/integrations/shares";
import { getGitBranch } from "../api/integrations/stitch";
import { errorText } from "../api/rooms";
import { filterReports, reportTitle, shareLink } from "./roomTools";

interface Props {
  workspaceId: string;
  onBusy: (busy: boolean) => void;
  onPick: (url: string, branch: string, title: string) => void;
}

/** Chọn một báo cáo `.ai/*.html` của Project rồi tạo link chia sẻ cho phòng. */
export function ProjectReportPicker({ workspaceId, onBusy, onPick }: Props) {
  const [files, setFiles] = useState<string[] | null>(null);
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const run = async (job: () => Promise<void>) => {
    setBusy(true);
    onBusy(true);
    setError("");
    try {
      await job();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
      onBusy(false);
    }
  };
  const toggle = () => {
    setOpen(!open);
    if (open) return;
    // Mỗi lần tìm máy chủ trả tối đa 25 mục theo tên, nên hỏi riêng REPORT và PLAN.
    void run(async () => {
      const found = await Promise.all([".ai/report", ".ai/plan", ".ai/"].map((q) => searchWorkspaceFiles(q, workspaceId)));
      setFiles(filterReports(found.flat()));
    });
  };
  const pick = (path: string) => void run(async () => {
    const { url } = await createShare(reportTitle(path), path, undefined, workspaceId);
    const git = await getGitBranch(workspaceId).catch(() => null);
    onPick(shareLink(url, location.origin), git?.branch ?? "", reportTitle(path));
    setOpen(false);
  });

  return (
    <div className="tm-picker">
      <button type="button" className="btn tm-outline" aria-expanded={open} disabled={busy} onClick={toggle}>Báo cáo HTML</button>
      {busy && <p role="status" className="tm-muted">Đang xử lý…</p>}
      {error && <p role="alert" className="tm-error">{error}</p>}
      {open && files && (
        <div className="tm-pick-list">
          {files.length === 0 && <p className="tm-muted">Project chưa có báo cáo .ai/*.html.</p>}
          {files.map((f) => <button type="button" key={f} className="tm-item" disabled={busy} onClick={() => pick(f)}>{f}</button>)}
        </div>
      )}
    </div>
  );
}
