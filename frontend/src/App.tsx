import { type CSSProperties, Suspense, lazy, useCallback, useEffect, useState } from "react";
import { attachSession, createWorkspace, getThread, updateWorkspaceFolder } from "./api";
import { AuthGate } from "./auth/AuthGate";
import { ChatPane } from "./chat/ChatPane";
import { useChatStream } from "./chat/useChatStream";
import { useAutoOpenArtifact } from "./overview/useAutoOpenArtifact";
const OverviewHost = lazy(() => import("./overview").then((m) => ({ default: m.OverviewHost })));
const OrchestratorModal = lazy(() => import("./settings/OrchestratorModal").then((m) => ({ default: m.OrchestratorModal })));
import { getStored } from "./shared/hooks/alertStorage";
import { IconX } from "./shared/icons";
import { useTheme } from "./shared/theme";
import { useIdeShortcuts } from "./shared/hooks/useIdeShortcuts";
import { useThreadAlerts } from "./shared/hooks/useThreadAlerts";
import { vi } from "./shared/vi";
import { Sidebar } from "./sidebar/Sidebar";
import { Topbar } from "./topbar/Topbar";
import { useAppData } from "./useAppData";
import { useRevert } from "./useRevert";
import { useThreadController } from "./useThreadController";
import { useWrapUp } from "./useWrapUp";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function App() {
  const { theme, toggle } = useTheme();
  const [authenticated, setAuthenticated] = useState(false); const [authKey, setAuthKey] = useState(0);
  const [menuOpen, setMenuOpen] = useState(false); const [overviewOpen, setOverviewOpen] = useState(false);
  const [rightWidth, setRightWidth] = useState(() => Number(getStored("cascade_right_w")) || 380);
  const [rightFile, setRightFile] = useState<{ key: number; path: string } | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [draftInject, setDraftInject] = useState<{ key: number; text: string } | null>(null);
  const [actionError, setActionError] = useState("");
  const onAuthenticated = useCallback(() => setAuthenticated(true), []);
  const { workersByMsg, ...chat } = useChatStream();
  const data = useAppData(authenticated, chat.activeRunThreadId !== null);
  const controller = useThreadController(data.upsertThread, data.removeLocalThread, authenticated, chat.streamingMsgId !== null);
  const thread = controller.activeDetail?.thread;
  const mode = thread?.execution_mode ?? controller.draftMode;
  const rawCli = thread?.preferred_cli ?? controller.draftCli;
  const lastCli = [...chat.messages].reverse().find((m) => m.role === "assistant" && m.cli)?.cli;
  const cli = rawCli === "auto" ? (lastCli ?? data.settings?.rotation_order[0] ?? "agy") : rawCli;
  const tier = thread?.preferred_tier ?? controller.draftTier;
  const activeId = controller.activeThreadId;
  const alerts = useThreadAlerts(activeId, chat.activeRunThreadId, data.threads);
  const resumeId = controller.activeDetail?.active_run_id;
  const activeWsId = thread ? thread.workspace_id : controller.draftWorkspaceId;
  const activeWs = data.workspaces.find((w) => w.id === activeWsId);
  const ready = !activeId || !!controller.activeDetail;
  useEffect(() => {
    if (!authenticated) { void chat.loadMessages(null); return; }
    if (!ready) return;
    void chat.loadMessages(activeId, resumeId);
  }, [authenticated, ready, activeId, resumeId, chat.loadMessages]);
  const sessions = controller.activeDetail?.native_sessions ?? [];
  const wrap = useWrapUp({ chat, activeId, cli, tier, autoWrap: data.settings?.auto_wrap_up === true,
    upsert: data.upsertThread, select: controller.selectThread, isActive: controller.isActiveThread,
    inject: (text) => setDraftInject({ key: Date.now(), text }), onError: setActionError, refreshSessions: controller.refreshSessions });
  const onCloseMenu = useCallback(() => setMenuOpen(false), []);
  const openRight = useCallback((path: string) => { setRightFile({ key: Date.now(), path }); setOverviewOpen(true); }, []);
  useAutoOpenArtifact(chat.messages, chat.streamingMsgId, activeWsId, openRight);
  const onToggleOv = useCallback(() => setOverviewOpen((o) => !o), []);
  const { sidebarCollapsed, toggleSidebar } = useIdeShortcuts(onCloseMenu, onToggleOv);
  const perform = (job: Promise<unknown>) => {
    setActionError("");
    return job.then(() => {}).catch(() => setActionError(vi.errors.generic));
  };
  const onRevert = useRevert(chat, activeId, perform, (text) => setDraftInject({ key: Date.now(), text }), controller.refreshSessions);
  const loggedOut = () => {
    setAuthenticated(false);
    setAuthKey((k) => k + 1);
    setSettingsOpen(false);
    setMenuOpen(false);
    void controller.selectThread(null);
  };
  const [bwrapHidden, setBwrapHidden] = useState(() => { try { return localStorage.getItem("cascade_hide_bwrap") === "1"; } catch { return false; } });
  const showBwrap = !bwrapHidden && data.health && !data.health.bwrap_ready && cli === "codex" && (mode === "plan" || mode === "edit");
  return <>
    <AuthGate key={authKey} onAuthenticated={onAuthenticated} />
    {authenticated && <div className={`app${sidebarCollapsed ? " sb-collapsed" : ""}${overviewOpen ? " has-right" : ""}`} style={{ "--right-w": `${rightWidth}px` } as CSSProperties}>
      <Sidebar open={menuOpen} onClose={() => setMenuOpen(false)} workspaces={data.workspaces} threads={data.threads}
        activeThreadId={activeId} activeWorkspaceId={activeWsId} activeRunThreadId={chat.activeRunThreadId}
        pinned={alerts.pinned} unreadIds={alerts.unreadIds} onTogglePin={alerts.togglePin}
        onSelectThread={(id) => {
          alerts.markRead(id);
          setMenuOpen(false);
          const go = () => perform(controller.selectThread(id));
          const doc = document as { startViewTransition?: (cb: () => void) => unknown };
          if (doc.startViewTransition) doc.startViewTransition(go); else go();
        }}
        onSelectProject={(wsId) => { setMenuOpen(false); controller.startDraft(wsId); }}
        onCreateThread={(wsId) => { setMenuOpen(false); controller.startDraft(wsId); }}
        onRenameThread={(id, title) => perform(controller.renameThread(id, title))}
        onDeleteThread={(id, cleanup) => perform(controller.removeThread(id, cleanup))}
        onCreateProject={async (input) => { const ws = await createWorkspace(input); data.refresh(); controller.startDraft(ws.id); }}
        onUpdateProjectFolder={async (id, path, name) => { await updateWorkspaceFolder(id, { path, name }); data.refresh(); }}
        onDeleteProject={async (id, deleteFiles) => { await controller.removeProject(id, deleteFiles, activeWsId === id); data.refresh(); }}
        onOpenSettings={() => setSettingsOpen(true)} onLoggedOut={loggedOut} onOpenFile={(path) => { setMenuOpen(false); openRight(path); }} />
      <main className="main">
        <Topbar workspaceName={activeWs?.name ?? vi.app.free} workspaceId={activeWsId} worktreeBranch={thread?.worktree_branch} running={!!chat.streamingMsgId} threadTitle={thread?.title ?? vi.topbar.untitled} executionMode={mode} activeCli={cli} quotas={data.quotas} theme={theme} menuOpen={menuOpen} sidebarCollapsed={sidebarCollapsed} overviewOpen={overviewOpen} onToggleMenu={() => setMenuOpen(!menuOpen)} onToggleSidebar={toggleSidebar} onToggleOverview={onToggleOv} onToggleTheme={toggle} onRefreshQuota={data.refreshQuotas} />
        {showBwrap && <div aria-live="polite" className="guard-banner warn"><span>{vi.errors.bwrap}</span><button type="button" className="btn icon ghost" aria-label={vi.app.close} onClick={() => { setBwrapHidden(true); try { localStorage.setItem("cascade_hide_bwrap", "1"); } catch { /* ignore */ } }}><IconX /></button></div>}
        {data.settings ? <ChatPane threadId={activeId} workersByMsg={workersByMsg}
          context={{ threadId: activeId, workspaceId: activeWsId, workspaces: data.workspaces, roles: controller.roles,
            selectedRole: thread?.agent_role ?? controller.draftRole, branch: thread?.worktree_branch,
            kanboardProjectId: activeWs?.kanboard_project_id ?? 0,
            onInjectTask: (text) => setDraftInject({ key: Date.now(), text }),
            nativeSessions: sessions, activeCli: cli, rolloverTurns: data.settings.context_guard.rollover_turns, remindTokens: data.settings.context_guard.manual_remind ? data.settings.context_guard.remind_tokens : undefined,
            wrapUpBusy: wrap.busy || !!chat.streamingMsgId, wrapUpRunning: wrap.busy, compactBusy: wrap.compactBusy,
            onCompact: (c) => void wrap.compact(c), onZeroCostRollover: wrap.quick, onWrapUp: wrap.start,
            onChangeRole: (role) => thread ? perform(controller.updateThreadPatch({ agent_role: role })) : controller.setDraftRole(role),
            onAttachSession: async (sessionCli, nativeId) => {
              const id = activeId ?? await controller.ensureThreadForSend(`Gắn phiên ${sessionCli}`);
              if (controller.isActiveThread(id)) await controller.attachNativeSession(sessionCli, nativeId);
              else await attachSession(id, sessionCli, nativeId);
            } }}
          list={{ ...chat, session: sessions.find((s) => s.cli === cli), rollingOver: wrap.busy, activeThread: thread, onRollover: wrap.start,
            onOpenFile: openRight,
            onRevert, continuation: activeId ? data.threads.find((t) => t.parent_thread_id === activeId) : undefined, onOpenThread: (id: string) => perform(controller.selectThread(id)) }}
          onAnswerQuestion={(qCli, content) => {
            if (!activeId || chat.streamingMsgId || wrap.busy) return Promise.resolve(false);
            const sent = chat.sendTurn(activeId, { content, cli: qCli, tier, auto_failover: true }); void perform(sent); return sent;
          }}
          empty={{ workspaces: data.workspaces, selectedWorkspaceId: controller.draftWorkspaceId,
            onSelectWorkspace: controller.setDraftWorkspaceId,
            quotas: data.quotas, worktree: controller.draftWorktree, onWorktree: controller.setDraftWorktree, onQuickTask: (text) => setDraftInject({ key: Date.now(), text }) }}
          composer={{ threadId: activeId, workspaceId: activeWsId, workspaces: data.workspaces, onSelectWorkspace: controller.setDraftWorkspaceId, draftInject,
            mode, cli, tier, model: thread ? (thread.preferred_model ?? "") : controller.draftModel,
            effort: (thread?.preferred_effort || controller.draftEffort || "medium") as "low" | "medium" | "high",
            models: data.models, settings: data.settings,
            busy: !!chat.streamingMsgId, disabled: !ready || chat.loading || wrap.busy,
            onChangeMode: (m) => thread ? perform(controller.updateThreadPatch({ execution_mode: m })) : controller.setDraftMode(m),
            onChangeCli: (c) => { if (thread) { void perform(controller.updateThreadPatch({ preferred_cli: c, preferred_model: "" })); } else { controller.setDraftCli(c); controller.setDraftModel(""); } },
            onChangeTier: (t) => thread ? perform(controller.updateThreadPatch({ preferred_tier: t })) : controller.setDraftTier(t),
            onChangeModel: (m) => thread ? perform(controller.updateThreadPatch({ preferred_model: m })) : controller.setDraftModel(m),
            onChangeEffort: (e) => thread ? perform(controller.updateThreadPatch({ preferred_effort: e })) : controller.setDraftEffort(e),
            ensureThread: controller.ensureThreadForSend, onSend: async (id, req) => {
              await controller.waitForUpdates();
              if (!controller.isActiveThread(id)) return false;
              const ok = await chat.sendTurn(id, req);
              if (ok) perform(getThread(id).then((detail) => data.upsertThread(detail.thread)));
              return ok;
            }, onStop: chat.stop }} /> : <div className="chat" aria-live="polite">{vi.app.loading}</div>}
      </main>
      <Suspense fallback={null}>{overviewOpen && <OverviewHost open={overviewOpen} width={rightWidth} workspaceId={activeWsId} workspaces={data.workspaces} kanboardProjectId={activeWs?.kanboard_project_id ?? 0} workers={Object.values(workersByMsg).flat()} externalFile={rightFile} running={!!chat.streamingMsgId} threadId={activeId} onResize={(w) => { setRightWidth(w); try { localStorage.setItem("cascade_right_w", String(w)); } catch { /* ignore */ } }} onClose={() => setOverviewOpen(false)} onInsertPrompt={(text) => setDraftInject({ key: Date.now(), text })} />}</Suspense>
      <Suspense fallback={null}>{settingsOpen && data.settings && <OrchestratorModal open={settingsOpen} settings={data.settings} models={data.models} onClose={() => setSettingsOpen(false)} onSaved={(next) => { data.setSettings(next); controller.refreshSessions(); }} onModelsRefreshed={data.setModels} />}</Suspense>
      {(actionError || controller.error || data.error || chat.streamError) && <div role="alert" className="toast-err">
        <span style={{ flex: 1 }}>{actionError || controller.error || data.error || chat.streamError}</span>{data.error && <button type="button" className="btn ghost" onClick={data.refresh}>{vi.app.retry}</button>}
        <button type="button" className="btn icon ghost" aria-label={vi.app.close} onClick={() => { setActionError(""); controller.clearError(); data.clearError(); chat.clearStreamError(); }}><IconX /></button></div>}
    </div>}
  </>;
}
