import { useEffect, useRef, useState } from "react";
import { getThread } from "./api";
// biome-ignore format: compact
import type { CliName, CliPref, ExecutionMode, KanboardTask, SendMessageReq, ThreadRow, WorkspaceInfo } from "./api/types";
import { kb } from "./kanboard/text";
import type { useThreadController } from "./useThreadController";

export type AppView = "chat" | "kanboard" | "teams" | "schedules" | "admin";
export interface RunTaskInput { task: KanboardTask; projectId: number; workspaceId: string; cli: CliPref; mode: ExecutionMode; crew?: boolean }

interface Deps {
  controller: ReturnType<typeof useThreadController>;
  ready: boolean;
  workspaces: WorkspaceInfo[];
  activeWsId: string | null;
  sendTurn: (thread: string, req: SendMessageReq) => Promise<boolean>;
  upsert: (row: ThreadRow) => void;
  inject: (text: string) => void;
  openCrew: () => void;
  onError: (message: string) => void;
}

/** View đang xem, thẻ đang chọn và luồng "Chạy thẻ này". Gọi sau effect loadMessages của App. */
export function useKanboardRunner(d: Deps) {
  const [view, setView] = useState<AppView>("chat");
  const [wsId, setWsId] = useState<string | null>(null);
  const [taskId, setTaskId] = useState<number | null>(null);
  const [starting, setStarting] = useState(false);
  const [pending, setPending] = useState<{ id: string; content: string; cli: CliName | "auto" } | null>(null);
  const lock = useRef(false);
  const activeId = d.controller.activeThreadId;

  // Gửi lượt đầu chỉ sau khi App đã loadMessages cho thread mới, để stream không bị ghi đè.
  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ chạy khi có lượt chờ hoặc thread đổi.
  useEffect(() => {
    if (!pending || pending.id !== activeId || !d.ready) return;
    const { id, content, cli } = pending;
    setPending(null);
    void d.sendTurn(id, { content, cli, tier: d.controller.draftTier, auto_failover: true }).then((ok) => {
      if (!ok) d.inject(content);
      else void getThread(id).then((detail) => d.upsert(detail.thread)).catch(() => {});
    });
  }, [pending, activeId, d.ready]);

  const openBoard = () => {
    const linked = (id: string | null) => d.workspaces.some((w) => w.id === id && (w.kanboard_project_id ?? 0) > 0);
    if (!wsId && linked(d.activeWsId)) setWsId(d.activeWsId);
    setView("kanboard");
  };
  const openTask = (id: number, projectId: number | null | undefined) => {
    const match = d.workspaces.filter((w) => w.kanboard_project_id === projectId);
    const ws = match.find((w) => w.id === d.activeWsId) ?? match[0];
    if (ws) setWsId(ws.id);
    setTaskId(ws ? id : null);
    setView("kanboard");
  };
  const runTask = async ({ task, projectId, workspaceId, cli, mode, crew }: RunTaskInput) => {
    if (lock.current) return;
    lock.current = true;
    setStarting(true);
    try {
      const id = await d.controller.createAndSelect(workspaceId, `#${task.id} ${task.title}`.slice(0, 60), {
        execution_mode: mode, preferred_cli: cli, worktree: false,
        preferred_model: cli === d.controller.draftCli ? d.controller.draftModel : "",
        kanboard_task_id: task.id, kanboard_project_id: projectId,
      });
      if (!d.controller.isActiveThread(id)) return d.onError(kb.notSent);
      const brief = `[Kanboard #${task.id}] ${task.title}${task.description ? `\n\n${task.description}` : ""}`;
      const content = crew ? `${brief}\n\n${kb.crewPrompt}` : brief;
      setPending({ id, content, cli });
      setView("chat");
      if (crew) d.openCrew();
    } catch {
      d.onError(kb.runFailed);
    } finally {
      lock.current = false;
      setStarting(false);
    }
  };
  return { view, setView, wsId, setWsId, taskId, setTaskId, starting, openBoard, openTask, runTask };
}
