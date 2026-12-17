import { useEffect, useState } from "react";
import { getGitBranch } from "../api";
import { vi } from "../shared/vi";

/** Nhánh Git của workspace; đọc lại khi một lượt bắt đầu hoặc kết thúc và khi quay lại cửa sổ. */
export function BranchChip({ workspaceId, running }: { workspaceId?: string | null; running: boolean }) {
  const [found, setFound] = useState<{ ws: string; branch: string | null } | null>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `running` đổi là lúc CLI có thể vừa đổi nhánh.
  useEffect(() => {
    if (!workspaceId) return;
    let alive = true;
    const load = () =>
      void getGitBranch(workspaceId)
        .then((r) => alive && setFound({ ws: workspaceId, branch: r.branch }))
        .catch(() => {});
    load();
    window.addEventListener("focus", load);
    return () => {
      alive = false;
      window.removeEventListener("focus", load);
    };
  }, [workspaceId, running]);

  const branch = found?.ws === workspaceId ? found?.branch : null;
  if (!branch) return null;
  return (
    <span className="branch-chip" title={`${vi.topbar.branch}: ${branch}`}>
      <svg className="i" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.75} aria-hidden="true">
        <circle cx="6" cy="5" r="2" />
        <circle cx="6" cy="19" r="2" />
        <circle cx="18" cy="8" r="2" />
        <path d="M6 7v10M18 10c0 4-12 2-12 7" />
      </svg>
      <span>{branch}</span>
    </span>
  );
}
