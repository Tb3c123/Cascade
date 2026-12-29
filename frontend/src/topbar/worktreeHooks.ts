import type { ThreadRow } from "../api/types";
import type { useChatStream } from "../chat/useChatStream";
import type { useThreadController } from "../useThreadController";

interface Args {
  controller: Pick<ReturnType<typeof useThreadController>, "reloadThread" | "removeThread">;
  chat: Pick<ReturnType<typeof useChatStream>, "loadMessages">;
  thread?: ThreadRow;
  perform: (job: Promise<unknown>) => unknown;
}

const sleep = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** Nối thanh tiến độ worktree với chat đang mở. */
export const worktreeHooks = ({ controller, chat, thread, perform }: Args) => ({
  state: thread?.worktree_state,
  onDelete: () => { if (thread) void perform(controller.removeThread(thread.id)); },
  /** Có tin chờ mà lượt chạy chưa kịp mở thì đọc lại vài lần; có `active_run_id` thì App tự nối luồng. */
  onReady: async (hadPending: boolean) => {
    if (!thread) return;
    let detail = await controller.reloadThread(thread.id);
    for (let i = 0; hadPending && i < 3 && detail && !detail.active_run_id; i++) {
      await sleep(1000);
      detail = await controller.reloadThread(thread.id);
    }
    if (detail && !detail.active_run_id) await chat.loadMessages(thread.id, null);
  },
});
export type WorktreeHooks = ReturnType<typeof worktreeHooks>;
