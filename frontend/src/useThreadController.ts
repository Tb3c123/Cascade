import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError, attachSession, createThread, deleteThread, deleteWorkspace, getThread, listRoles, patchThread } from "./api";
import type { CreateThreadReq, PatchThreadReq } from "./api/threads";
// biome-ignore format: compact
import type { AgentRoleInfo, CliName, CliPref, EffortLevel, ExecutionMode, ThreadDetail, ThreadRow, TierName } from "./api/types";
import { getStored } from "./shared/hooks/alertStorage";
import { vi } from "./shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function useThreadController(upsert: (row: ThreadRow) => void, remove: (id: string) => void, authenticated = true, streaming = false) {
  const [activeThreadId, setActiveId] = useState<string | null>(null);
  const [activeDetail, setDetail] = useState<ThreadDetail | null>(null);
  const [draftWorkspaceId, setDraftWorkspaceId] = useState<string | null>(null);
  const [draftMode, setDraftMode] = useState<ExecutionMode>("auto");
  const [draftCli, setDraftCli] = useState<CliPref>("agy");
  const [draftTier, setDraftTier] = useState<TierName>("balanced");
  const [draftModel, setDraftModel] = useState("gemini-4-hydrogen");
  const [draftEffort, setDraftEffort] = useState<EffortLevel>("medium");
  const [draftRole, setDraftRole] = useState("dev-pm-lead");
  const [draftWorktree, setDraftWorktree] = useState(false);
  const [roles, setRoles] = useState<AgentRoleInfo[]>([]);
  const [error, setError] = useState("");
  const selection = useRef(0);
  const current = useRef<string | null>(null);
  const creating = useRef<Promise<string> | null>(null);
  const queue = useRef(Promise.resolve());
  const wsId = activeDetail ? activeDetail.thread.workspace_id : draftWorkspaceId;
  useEffect(() => {
    if (!authenticated) return;
    let alive = true;
    setRoles([]);
    void listRoles(wsId ?? "sandbox").then((items) => { if (alive) setRoles(items); })
      .catch(() => { if (alive) setError(vi.errors.network); });
    return () => { alive = false; };
  }, [wsId, authenticated]);
  const selectThread = useCallback(async (id: string | null) => {
    const version = ++selection.current;
    current.current = id;
    setActiveId(id);
    try { if (id) localStorage.setItem("cascade_thread", id); else localStorage.removeItem("cascade_thread"); } catch { /* Storage is optional. */ }
    setDetail(null);
    setError("");
    if (!id) return;
    try {
      const detail = await getThread(id);
      if (version === selection.current) { setDetail(detail); upsert(detail.thread); }
    } catch (err) {
      if (version !== selection.current) return;
      if (err instanceof ApiError && err.status === 404) {
        current.current = null; setActiveId(null); setDetail(null); setError("");
        try { localStorage.removeItem("cascade_thread"); } catch { /* Storage is optional. */ }
      } else setError(err instanceof ApiError && err.status > 0 && err.message ? err.message : vi.errors.network);
    }
  }, [upsert]);
  useEffect(() => {
    if (!authenticated) return;
    try { const id = getStored("cascade_thread"); if (id) void selectThread(id); } catch { /* Storage is optional. */ }
  }, [authenticated, selectThread]);
  /** Số lượt, ngữ cảnh và mức cảnh báo do máy chủ tính: đọc lại sau mỗi lượt, khi hoàn tác và khi đổi cài đặt. */
  const refreshSessions = useCallback(() => {
    const id = current.current;
    if (!id) return;
    getThread(id).then(({ native_sessions, thread }) => { if (current.current === id) setDetail((d) => d && { ...d, native_sessions, thread: { ...d.thread, archived_at: thread.archived_at } }); })
      .catch(() => { /* Giữ số cũ, lượt sau đọc lại. */ });
  }, []);
  /** Đọc lại chat đang mở mà không xóa màn hình; đã chuyển chat thì trả `null`. */
  const reloadThread = useCallback((id: string) => getThread(id).then((d) => { if (current.current !== id) return null; upsert(d.thread); setDetail(d); return d; }, () => null), [upsert]);
  const wasStreaming = useRef(streaming);
  useEffect(() => {
    const ended = wasStreaming.current && !streaming;
    wasStreaming.current = streaming;
    if (ended) refreshSessions();
  }, [streaming, refreshSessions]);
  const startDraft = useCallback((workspaceId: string | null) => {
    setDraftWorkspaceId(workspaceId);
    void selectThread(null);
  }, [selectThread]);
  const createAndSelect = async (workspaceId: string | null, title: string = vi.topbar.untitled, extra?: Partial<CreateThreadReq>): Promise<string> => {
    const version = ++selection.current;
    const row = await createThread({ title, workspace_id: workspaceId, execution_mode: draftMode,
      preferred_cli: draftCli, preferred_tier: draftTier, preferred_model: draftModel, preferred_effort: draftEffort,
      agent_role: draftRole, skills: [], worktree: draftWorktree && !!workspaceId, ...extra });
    setDraftWorktree(false);
    upsert(row);
    if (selection.current === version) {
      current.current = row.id;
      setActiveId(row.id);
      try { localStorage.setItem("cascade_thread", row.id); } catch { /* Storage is optional. */ }
      setDetail({ thread: row, native_sessions: [], has_active_run: false, active_run_id: null });
    }
    return row.id;
  };
  const ensureThreadForSend = async (content: string) => {
    if (current.current) return current.current;
    if (!creating.current) creating.current = createAndSelect(draftWorkspaceId, content.trim().slice(0, 60) || vi.topbar.untitled);
    try { return await creating.current; }
    finally { creating.current = null; }
  };
  const updateThreadPatch = (patch: PatchThreadReq) => {
    const detail = activeDetail;
    if (!detail) return Promise.resolve();
    const optimistic = { ...detail.thread, ...patch };
    setDetail({ ...detail, thread: optimistic });
    upsert(optimistic);
    queue.current = queue.current.then(async () => {
      try { await patchThread(detail.thread.id, patch); }
      catch {
        setError(vi.settings.saveFailed);
        const fresh = await getThread(detail.thread.id);
        upsert(fresh.thread);
        if (current.current === fresh.thread.id) setDetail(fresh);
      }
    }).catch(() => setError(vi.errors.network));
    return queue.current;
  };
  const markArchived = (id: string, archived_at: number | null) => setDetail((d) => d && d.thread.id === id ? { ...d, thread: { ...d.thread, archived_at } } : d);
  const renameThread = async (id: string, title: string) => {
    const row = await patchThread(id, { title });
    upsert(row);
    if (current.current === id) setDetail((d) => d ? { ...d, thread: row } : d);
  };
  const removeThread = async (id: string, cleanupNative = true) => {
    const failed = (await deleteThread(id, cleanupNative, (m) => window.confirm(`${m}\n\nVẫn xóa chat và nhánh?`))).cleanup?.failed;
    remove(id);
    if (current.current === id) await selectThread(null);
    warnCleanup(failed);
  };
  /** Gọi sau selectThread vì hàm đó xoá thông báo lỗi. */
  const warnCleanup = (failed?: string[]) => { if (failed?.length) setError(vi.storage.cleanupFailed(failed)); };
  const removeProject = async (id: string, deleteFiles: boolean, wasActive: boolean) => {
    const failed = (await deleteWorkspace(id, deleteFiles)).cleanup?.failed;
    if (wasActive) await selectThread(null);
    warnCleanup(failed);
  };
  const attachNativeSession = async (cli: CliName, nativeId: string) => {
    const id = current.current;
    if (!id) return;
    try {
      await attachSession(id, cli, nativeId);
      const detail = await getThread(id);
      if (current.current === id) setDetail(detail);
    } catch (error) { setError(vi.errors.generic); throw error; }
  };
  return { activeThreadId, activeDetail, draftWorkspaceId, setDraftWorkspaceId, draftMode, setDraftMode,
    draftCli, setDraftCli, draftTier, setDraftTier, draftModel, setDraftModel, draftEffort, setDraftEffort,
    draftRole, setDraftRole, draftWorktree, setDraftWorktree,
    roles, error, clearError: () => setError(""), waitForUpdates: () => queue.current, selectThread, startDraft, createAndSelect, renameThread, removeThread, removeProject,
    refreshSessions, reloadThread, markArchived, updateThreadPatch, attachNativeSession, ensureThreadForSend, isActiveThread: (id: string) => current.current === id };
}
