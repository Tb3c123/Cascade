import { useCallback, useEffect, useRef, useState } from "react";
import {
  getHealth,
  getModels,
  getOrchestratorSettings,
  getQuota,
  listWorkspaces,
  refreshQuota,
} from "./api";
import type {
  CliQuotaView,
  HealthInfo,
  ModelCatalog,
  OrchestratorSettings,
  WorkspaceInfo,
} from "./api/types";
import { vi } from "./shared/vi";
import { visibleWorkspaces } from "./sidebar/threadList";
import { useThreadList } from "./sidebar/useThreadList";

/** Ô chọn model phát sự kiện này khi được mở. */
export const MODELS_STALE = "cascade:models-stale";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function useAppData(authenticated: boolean, runHint = false) {
  const [workspaces, setWorkspaces] = useState<WorkspaceInfo[]>([]);
  const [models, setModels] = useState<ModelCatalog>({ fetched_at: 0, agy: [], claude: [], codex: [] });
  const [quotas, setQuotas] = useState<CliQuotaView[]>([]);
  const [settings, setSettings] = useState<OrchestratorSettings | null>(null);
  const [health, setHealth] = useState<HealthInfo | null>(null);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(false);
  const [refreshKey, setRefreshKey] = useState(0);
  const quotaAt = useRef(Date.now());
  const pinFailed = useCallback(() => setError(vi.errors.network), []);
  const { threads, pinned, togglePin, load, upsertThread, removeLocalThread, archive } = useThreadList(authenticated, pinFailed, refreshKey);
  // biome-ignore lint/correctness/useExhaustiveDependencies: refreshKey explicitly requests a new bootstrap.
  useEffect(() => {
    if (!authenticated) return;
    let alive = true;
    setLoading(true);
    setError("");
    const accept = <T,>(setter: (value: T) => void) => (value: T) => { if (alive) setter(value); };
    quotaAt.current = Date.now();
    void Promise.allSettled([
      listWorkspaces().then(visibleWorkspaces).then(accept(setWorkspaces)), load(() => alive),
      getModels().then(accept(setModels)), getQuota().then(accept(setQuotas)),
      getOrchestratorSettings().then(accept(setSettings)), getHealth().then(accept(setHealth)),
    ]).then((results) => {
      if (!alive) return;
      setLoading(false);
      if (results.some((r) => r.status === "rejected")) setError(vi.errors.network);
    });
    // Mỗi lần dò quota máy chủ phải chạy cả ba CLI: hỏi thưa và không hỏi khi tab đang ẩn.
    const poll = () => {
      if (document.visibilityState !== "visible") return;
      quotaAt.current = Date.now();
      void getQuota().then(accept(setQuotas)).catch(() => { if (alive) setError(vi.errors.network); });
    };
    let timer = setInterval(poll, 300_000);
    // Quay lại tab mà số liệu đã cũ thì hỏi ngay, rồi đếm lại chu kỳ để không hỏi trùng.
    const onVisible = () => {
      if (document.visibilityState !== "visible" || Date.now() - quotaAt.current < 300_000) return;
      clearInterval(timer);
      timer = setInterval(poll, 300_000);
      poll();
    };
    document.addEventListener("visibilitychange", onVisible);
    return () => { alive = false; clearInterval(timer); document.removeEventListener("visibilitychange", onVisible); };
  }, [authenticated, refreshKey, load]);
  // Danh mục model: tải lại khi mở ô chọn hoặc quay lại tab, nếu bản đang có cũ hơn 2 phút.
  const modelsAt = useRef(Date.now());
  useEffect(() => {
    if (!authenticated) return;
    const maybe = () => {
      if (document.visibilityState !== "visible" || Date.now() - modelsAt.current < 120_000) return;
      modelsAt.current = Date.now();
      void getModels().then(setModels).catch(() => {});
    };
    window.addEventListener(MODELS_STALE, maybe);
    document.addEventListener("visibilitychange", maybe);
    return () => { window.removeEventListener(MODELS_STALE, maybe); document.removeEventListener("visibilitychange", maybe); };
  }, [authenticated]);
  // Sequential polling only while some thread is running, avoiding overlapping requests.
  const anyRunning = runHint || threads.some((t) => t.has_active_run);
  useEffect(() => {
    if (!authenticated || !anyRunning) return;
    let alive = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const poll = () => {
      timer = setTimeout(() => {
        void load(() => alive).catch(() => {}).finally(() => { if (alive) poll(); });
      }, 3500);
    };
    poll();
    return () => { alive = false; clearTimeout(timer); };
  }, [authenticated, anyRunning, load]);
  const refreshQuotas = useCallback(async () => {
    try { setQuotas(await refreshQuota()); quotaAt.current = Date.now(); }
    catch { setError(vi.errors.network); }
  }, []);
  return { workspaces, threads, pinned, togglePin, archive, models, quotas, settings, health, error, clearError: () => setError(""), loading,
    setModels, setSettings, upsertThread, removeLocalThread, refreshQuotas,
    refresh: () => setRefreshKey((key) => key + 1) };
}
