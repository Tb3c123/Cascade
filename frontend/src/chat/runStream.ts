import type { Dispatch, SetStateAction } from "react";
import { listMessages, openThreadStream } from "../api";
import type { SwitchBannerInfo } from "../api/types";
import { mergeSkillMaps } from "../shared/messageSkills";
import { vi } from "../shared/vi";
import type { ChatState } from "./chatState";
import { liveHandlers, touchRun } from "./liveStream";
import { mergeLatest } from "./messagePaging";
import { mergeSegments } from "./segmentModel";
import { mergeTool } from "./tools/toolTiming";
import { updateWorkers } from "./workerRuns";

interface RunCtx {
  thread: string;
  id: string;
  msg: string;
  set: Dispatch<SetStateAction<ChatState>>;
  finish: () => void;
  /** Lượt này còn là lượt đang theo dõi. */
  current: () => boolean;
  viewing: () => boolean;
}

/** Nối luồng SSE của một lượt vào trạng thái chat. */
// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function openRunStream({ thread, id, msg, set, finish, current, viewing }: RunCtx) {
  let replay = "";
  let failure: { from: SwitchBannerInfo["from"]; reason: string } | null = null;
  const extra = liveHandlers(msg, set, current);
  const touch = (info: ChatState["runInfo"]) => (extra.live() ? touchRun(info) : info);
  return openThreadStream(thread, id, {
    ...extra.handlers,
    onToken: (e) => {
      if (!current()) return;
      replay += e.text;
      set((s) => ({ ...s, runInfo: touch(s.runInfo), messages: s.messages.map((m) => m.id === e.message_id ? { ...m, content: replay } : m) }));
    },
    onThinking: (e) => {
      if (current()) set((s) => ({ ...s, runInfo: touch(s.runInfo), thinkingByMsg: { ...s.thinkingByMsg, [e.message_id]: (s.thinkingByMsg[e.message_id] ?? "") + e.text } }));
    },
    onTool: (e) => {
      if (current()) set((s) => ({ ...s, runInfo: touch(s.runInfo), toolsByMsg: { ...s.toolsByMsg, [msg]: mergeTool(s.toolsByMsg[msg], e) } }));
    },
    onWorker: (e) => {
      if (current()) set((s) => ({ ...s, workersByMsg: updateWorkers(s.workersByMsg, e, extra.live()) }));
    },
    onQuestion: (e) => {
      if (current()) set((s) => ({ ...s, questionsByMsg: { ...s.questionsByMsg, [e.message_id]: e.question } }));
    },
    onHandoff: (e) => {
      if (!current()) return;
      const from = failure?.from ?? e.from_cli;
      const reason = failure?.reason ?? e.reason ?? e.kind;
      failure = null;
      set((s) => ({ ...s, banners: from && from !== e.to_cli ? [...s.banners, { from, to: e.to_cli, reason }] : s.banners,
        messages: s.messages.map((m) => m.id === msg ? { ...m, cli: e.to_cli } : m) }));
    },
    onFailover: (e) => {
      failure = { from: e.from_cli, reason: e.reason };
      if (current()) set((s) => ({ ...s, toolsByMsg: { ...s.toolsByMsg,
        [msg]: [...(s.toolsByMsg[msg] ?? []), { tool_id: `failover-${Date.now()}`, name: e.from_cli,
          phase: "failover", summary: `${e.from_model}: ${e.reason}` }] } }));
    },
    onDone: (e) => {
      if (!current()) return;
      let hasRunning = false;
      set((s) => {
        hasRunning = (s.workersByMsg[msg] ?? []).some((w) => w.status === "running");
        return { ...s, messages: s.messages.map((m) => m.id === e.message_id ? { ...m, cli: e.cli, status: e.status } : m),
          modelByMsg: { ...s.modelByMsg, [msg]: e.model },
          lastDone: { due: e.status === "complete" && e.context_guard === "rollover_due" } };
      });
      const switched = failure;
      if (switched && switched.from !== e.cli) set((s) => ({ ...s, banners: [...s.banners, { ...switched, to: e.cli }] }));
      finish();
      // Phiên CLI có thể vừa được làm mới trong lượt này: chỉ lấy lại mốc chặng.
      void listMessages(thread).then((page) => {
        if (current() && viewing()) set((s) => ({ ...s, segments: mergeSegments(s.segments, page.segments), skillsByMsg: mergeSkillMaps(s.skillsByMsg, page.skills) }));
      }).catch(() => {});
      if (hasRunning) setTimeout(() => {
        if (current() && viewing()) void listMessages(thread).then((page) => {
          if (current() && viewing()) set((s) => {
            const workersByMsg = { ...s.workersByMsg }; delete workersByMsg[msg];
            return { ...s, ...mergeLatest(s, page), workersByMsg };
          });
        }).catch(() => {});
      }, 2500);
    },
    onError: (e) => {
      if (!current()) return;
      set((s) => ({ ...s, streamError: e.message || vi.chat.sendFailed,
        messages: s.messages.map((m) => m.id === msg ? { ...m, status: "error" } : m) }));
      finish();
    },
    onConnectionError: () => { if (current()) set((s) => ({ ...s, streamError: vi.chat.streamLost })); },
  });
}
