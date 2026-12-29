import { type CSSProperties, Suspense, useCallback, useEffect, useState } from "react";
import { attachSession, createWorkspace, updateWorkspaceFolder } from "./api";
import { AuthGate } from "./auth/AuthGate";
import { ChatPane } from "./chat/ChatPane";
import { textSender } from "./chat/textSender";
import { composerProps } from "./composer/composerProps";
import { useChatStream } from "./chat/useChatStream";
import { KanboardView } from "./kanboard/KanboardView";
import { AdminView, OverviewHost, SchedulesPage, TeamsView } from "./lazyViews";
import { NotificationBell, useNotifications } from "./notifications";
import { useAutoOpenArtifact } from "./overview/useAutoOpenArtifact";
import { getStored } from "./shared/hooks/alertStorage";
import { BwrapBanner, ErrorToast } from "./shared/AppNotices";
import { useIdeShortcuts } from "./shared/hooks/useIdeShortcuts";
import { useThreadAlerts } from "./shared/hooks/useThreadAlerts";
import { useTheme } from "./shared/theme";
import { oracleNotice } from "./shared/oracle"; import { vi } from "./shared/vi";
import { AppRail } from "./sidebar/AppRail"; import { Sidebar } from "./sidebar/Sidebar";
import { Topbar } from "./topbar/Topbar";
import { worktreeHooks } from "./topbar/worktreeHooks";
import { useAppData } from "./useAppData";
import { useKanboardRunner } from "./useKanboardRunner";
import { useRevert } from "./useRevert";
import { useRoomNav } from "./useRoomNav";
import { useThreadController } from "./useThreadController";
import { useWrapUp } from "./useWrapUp";
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function App() {
  const { theme, toggle } = useTheme();
  const [authenticated, setAuthenticated] = useState(false); const [authKey, setAuthKey] = useState(0);
  const [menuOpen, setMenuOpen] = useState(false); const [overviewOpen, setOverviewOpen] = useState(false);
  const [rightWidth, setRightWidth] = useState(() => Number(getStored("cascade_right_w")) || 380);
  const [rightFile, setRightFile] = useState<{ key: number; path: string } | null>(null);
  const [draftInject, setDraftInject] = useState<{ key: number; text: string } | null>(null);
  const [actionError, setActionError] = useState("");
  const [crewKey, setCrewKey] = useState(0);
  const openCrew = () => { setCrewKey(Date.now()); setOverviewOpen(true); };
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
  const inject = (text: string) => setDraftInject({ key: Date.now(), text });
  // Phải đứng sau effect loadMessages ở trên: lượt đầu của "Chạy thẻ này" gửi sau khi thread đã nạp.
  const runner = useKanboardRunner({ controller, ready, workspaces: data.workspaces, activeWsId, sendTurn: chat.sendTurn, upsert: data.upsertThread, inject, openCrew, onError: setActionError });
  const notes = useNotifications(authenticated, runner.view === "chat" ? activeId : null);
  const alerts = useThreadAlerts(activeId, chat.activeRunThreadId, data.threads, notes.readThread);
  const nav = useRoomNav(runner.setView, () => setMenuOpen(false), data.refresh, controller);
  const wrap = useWrapUp({ chat, activeId, cli, tier, autoWrap: data.settings?.auto_wrap_up === true,
    upsert: data.upsertThread, select: controller.selectThread, isActive: controller.isActiveThread,
    inject, onError: setActionError, refreshSessions: controller.refreshSessions });
  const onCloseMenu = useCallback(() => setMenuOpen(false), []);
  const openRight = useCallback((path: string) => { setCrewKey(0); setRightFile({ key: Date.now(), path }); setOverviewOpen(true); }, []);
  useAutoOpenArtifact(chat.messages, chat.streamingMsgId, activeWsId, openRight);
  const toggleOverview = useCallback(() => { if (runner.view === "chat") setOverviewOpen((o) => !o); else { runner.setView("chat"); setOverviewOpen(true); } }, [runner.view, runner.setView]);
  const { sidebarCollapsed, toggleSidebar } = useIdeShortcuts(onCloseMenu, toggleOverview);
  const openAdmin = () => { setMenuOpen(false); runner.setView("admin"); };
  const selectThread = (id: string) => {
    alerts.markRead(id);
    setMenuOpen(false);
    runner.setView("chat");
    const go = () => perform(controller.selectThread(id));
    const doc = document as { startViewTransition?: (cb: () => void) => unknown };
    if (doc.startViewTransition) doc.startViewTransition(go); else go();
  };
  const perform = (job: Promise<unknown>) => {
    setActionError("");
    return job.then(() => {}).catch((e) => setActionError(oracleNotice(e) ?? vi.errors.generic));
  };
  const sendText = textSender({ chat, activeId, busy: wrap.busy, cli: rawCli, tier, perform });
  const onRevert = useRevert(chat, activeId, perform, inject, controller.refreshSessions);
  const loggedOut = () => {
    setAuthenticated(false);
    setAuthKey((k) => k + 1);
    setMenuOpen(false);
    runner.setView("chat");
    void controller.selectThread(null);
  };
  const bell = <NotificationBell notes={notes} onOpen={(n) => nav.openNotification(n, selectThread)} />;
  return <>
    <AuthGate key={authKey} onAuthenticated={onAuthenticated} />
    {authenticated && <div className={`app${sidebarCollapsed ? " sb-collapsed" : ""}${overviewOpen ? " has-right" : ""}${runner.view !== "chat" ? ` view-${runner.view}` : ""}`} style={{ "--right-w": `${rightWidth}px` } as CSSProperties}>
      <AppRail view={runner.view} onChat={() => runner.setView("chat")} onKanboard={() => { setMenuOpen(false); runner.openBoard(); }} onTeams={nav.openTeams} onSchedules={() => runner.setView("schedules")} onSettings={openAdmin} unread={notes.unread} />
      <Sidebar open={menuOpen} onClose={() => setMenuOpen(false)} workspaces={data.workspaces} threads={data.threads}
        activeThreadId={activeId} activeWorkspaceId={activeWsId} activeRunThreadId={chat.activeRunThreadId}
        pinned={data.pinned} unreadIds={alerts.unreadIds} onTogglePin={data.togglePin} archive={{ ...data.archive, setArchived: (id, on) => perform(data.archive.setArchived(id, on).then((at) => controller.markArchived(id, at))) }}
        onSelectThread={selectThread}
        onSelectProject={(wsId) => { setMenuOpen(false); controller.startDraft(wsId); }}
        onCreateThread={(wsId) => { setMenuOpen(false); controller.startDraft(wsId); }}
        onRenameThread={(id, title) => perform(controller.renameThread(id, title))}
        onDeleteThread={(id, cleanup) => perform(controller.removeThread(id, cleanup))}
        onCreateProject={async (input) => { const ws = await createWorkspace(input); data.refresh(); controller.startDraft(ws.id); }}
        onUpdateProjectFolder={async (id, path, name) => { await updateWorkspaceFolder(id, { path, name }); data.refresh(); }}
        onDeleteProject={async (id, deleteFiles) => { await controller.removeProject(id, deleteFiles, activeWsId === id); data.refresh(); }}
        onOpenProjectRoom={nav.openProject}
        onLoggedOut={loggedOut} />
      <main className="main">
        <Topbar workspaceName={activeWs?.name ?? vi.app.free} workspaceId={activeWsId} threadId={activeId} worktreeBranch={thread?.worktree_branch} running={!!chat.streamingMsgId} threadTitle={thread?.title ?? vi.topbar.untitled} executionMode={mode} activeCli={cli} quotas={data.quotas} theme={theme} menuOpen={menuOpen} sidebarCollapsed={sidebarCollapsed} overviewOpen={overviewOpen} onToggleMenu={() => setMenuOpen(!menuOpen)} onToggleSidebar={toggleSidebar} onToggleOverview={toggleOverview} onOpenCrew={openCrew} onToggleTheme={toggle} onRefreshQuota={data.refreshQuotas} bell={bell} />
        <BwrapBanner needed={!!data.health && !data.health.bwrap_ready && cli === "codex" && (mode === "plan" || mode === "edit")} />
        {data.settings ? <ChatPane threadId={activeId} workersByMsg={workersByMsg}
          context={{ threadId: activeId, workspaceId: activeWsId, workspaces: data.workspaces, roles: controller.roles,
            selectedRole: thread?.agent_role ?? controller.draftRole, branch: thread?.worktree_branch, worktree: worktreeHooks({ controller, chat, thread, perform }),
            kanboardProjectId: activeWs?.kanboard_project_id ?? 0,
            worktreeAgent: { thread, running: !!chat.streamingMsgId || wrap.busy, plan: mode === "plan", send: sendText },
            onInjectTask: inject, kanboardTaskId: thread?.kanboard_task_id, onOpenKanboard: (taskId: number) => runner.openTask(taskId, thread?.kanboard_project_id),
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
          onAnswerQuestion={(qCli, content) => sendText(content, qCli)}
          empty={{ workspaces: data.workspaces, selectedWorkspaceId: controller.draftWorkspaceId,
            onSelectWorkspace: controller.setDraftWorkspaceId,
            quotas: data.quotas, worktree: controller.draftWorktree, onWorktree: controller.setDraftWorktree, onQuickTask: inject }}
          composer={composerProps({ controller, chat, data, thread, activeId, activeWsId, mode, cli, tier, draftInject, disabled: !ready || chat.loading || wrap.busy, perform })} /> : <div className="chat" aria-live="polite">{vi.app.loading}</div>}
      </main>
      {runner.view === "kanboard" && <KanboardView workspaces={data.workspaces} wsId={runner.wsId} taskId={runner.taskId} starting={runner.starting}
        onSelectWorkspace={runner.setWsId} onSelectTask={runner.setTaskId} onOpenThread={selectThread} onRun={(input) => void runner.runTask(input)} onOpenSettings={openAdmin} />}
      <Suspense fallback={null}>{runner.view === "teams" && <TeamsView bell={bell} onView={notes.view} workspaces={data.workspaces} request={nav.request} onClose={() => runner.setView("chat")} onOpenThread={selectThread} onOpenWorkspace={nav.openWorkspace} />}</Suspense>
      <Suspense fallback={null}>{runner.view === "schedules" && <SchedulesPage onOpenThread={selectThread} onClose={() => runner.setView("chat")} />}</Suspense>
      <Suspense fallback={null}>{overviewOpen && <OverviewHost open={overviewOpen} width={rightWidth} workspaceId={activeWsId} workspaces={data.workspaces} kanboardProjectId={activeWs?.kanboard_project_id ?? 0} workers={Object.values(workersByMsg).flat()} externalFile={rightFile} crewKey={crewKey} running={!!chat.streamingMsgId} threadId={activeId} onResize={(w) => { setRightWidth(w); try { localStorage.setItem("cascade_right_w", String(w)); } catch { /* ignore */ } }} onClose={() => { setCrewKey(0); setOverviewOpen(false); }} onInsertPrompt={inject} onOpenSchedules={() => runner.setView("schedules")} onOpenThread={selectThread} />}</Suspense>
      <Suspense fallback={null}>{runner.view === "admin" && <AdminView settings={data.settings} models={data.models} onSaved={(next) => { data.setSettings(next); controller.refreshSessions(); }} onModelsRefreshed={data.setModels} onClose={() => runner.setView("chat")} />}</Suspense>
      <ErrorToast message={actionError || controller.error || data.error || chat.streamError} onRetry={data.error ? data.refresh : undefined}
        onClose={() => { setActionError(""); controller.clearError(); data.clearError(); chat.clearStreamError(); }} />
    </div>}
  </>;
}
