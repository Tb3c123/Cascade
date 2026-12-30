import type { Dispatch, SetStateAction } from "react";
import type { LiveHandlers } from "../api/stream";
import { publishFactory } from "../factory/store";
import { mergeSkillMaps } from "../shared/messageSkills";
import { type RunInfo, serverNow, syncServerClock } from "../shared/observability";
import type { ChatState } from "./chatState";
import { applySnapshotWorkers } from "./workerRuns";

/** Sự kiện ngay sau `run_snapshot` là bản phát lại: không được tính là hoạt động mới. */
const REPLAY_MS = 2000;

export const touchRun = (info: RunInfo | null): RunInfo | null => info && { ...info, last_event_at: serverNow() };

export function liveHandlers(msg: string, set: Dispatch<SetStateAction<ChatState>>, current: () => boolean) {
  let snapshotAt = 0;
  const handlers: LiveHandlers = {
    onRunSnapshot: (e) => {
      if (!current()) return;
      snapshotAt = Date.now();
      syncServerClock(e.server_now);
      publishFactory(e.factory);
      set((s) => ({ ...s, runInfo: e.run_info ?? null, workersByMsg: applySnapshotWorkers(s.workersByMsg, msg, e.workers) }));
    },
    onFactory: publishFactory,
    onSkill: ({ message_id, ...skill }) => {
      if (current()) set((s) => ({ ...s, skillsByMsg: mergeSkillMaps(s.skillsByMsg, { [message_id]: [skill] }) }));
    },
  };
  return { handlers, live: () => Date.now() - snapshotAt > REPLAY_MS };
}
