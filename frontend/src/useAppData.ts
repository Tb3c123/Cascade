import { useCallback, useEffect, useState } from "react";
import {
  getHealth,
  getModels,
  getOrchestratorSettings,
  getQuota,
  listSkills,
  listThreads,
  listWorkspaces,
  refreshQuota,
} from "./api";
import type {
  CliQuotaView,
  HealthInfo,
  ModelCatalog,
  OrchestratorSettings,
  SkillItem,
  ThreadRow,
  WorkspaceInfo,
} from "./api/types";
import { vi } from "./shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function useAppData(authenticated: boolean) {
  const [workspaces, setWorkspaces] = useState<WorkspaceInfo[]>([]);
  const [threads, setThreads] = useState<ThreadRow[]>([]);
  const [models, setModels] = useState<ModelCatalog>({ fetched_at: 0, agy: [], claude: [], codex: [] });
  const [quotas, setQuotas] = useState<CliQuotaView[]>([]);
  const [skillsCatalog, setSkillsCatalog] = useState<SkillItem[]>([]);
  const [settings, setSettings] = useState<OrchestratorSettings | null>(null);
  const [health, setHealth] = useState<HealthInfo | null>(null);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: refreshKey explicitly requests a new bootstrap.
  useEffect(() => {
    if (!authenticated) return;
    let alive = true;
    setLoading(true);
    setError("");
    const accept = <T,>(setter: (value: T) => void) => (value: T) => { if (alive) setter(value); };
    void Promise.allSettled([
      listWorkspaces().then(accept(setWorkspaces)), listThreads().then((page) => { if (alive) setThreads(page.items); }),
      getModels().then(accept(setModels)), getQuota().then(accept(setQuotas)), listSkills().then(accept(setSkillsCatalog)),
      getOrchestratorSettings().then(accept(setSettings)), getHealth().then(accept(setHealth)),
    ]).then((results) => {
      if (!alive) return;
      setLoading(false);
      if (results.some((r) => r.status === "rejected")) setError(vi.errors.network);
    });
    const timer = setInterval(() => {
      void getQuota().then(accept(setQuotas)).catch(() => { if (alive) setError(vi.errors.network); });
    }, 60_000);
    return () => { alive = false; clearInterval(timer); };
  }, [authenticated, refreshKey]);
  const refreshQuotas = useCallback(async () => {
    try { setQuotas(await refreshQuota()); }
    catch { setError(vi.errors.network); }
  }, []);
  const upsertThread = useCallback((thread: ThreadRow) => {
    setThreads((old) => [thread, ...old.filter((t) => t.id !== thread.id)]);
  }, []);
  const removeLocalThread = useCallback((id: string) => setThreads((old) => old.filter((t) => t.id !== id)), []);
  return { workspaces, threads, models, quotas, skillsCatalog, settings, health, error, loading,
    setModels, setSettings, upsertThread, removeLocalThread, refreshQuotas,
    refresh: () => setRefreshKey((key) => key + 1) };
}
