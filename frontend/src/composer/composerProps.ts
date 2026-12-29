import { getOrchestratorSettings, getThread } from "../api";
import type { CliName, ExecutionMode, ThreadRow, TierName } from "../api/types";
import type { useChatStream } from "../chat/useChatStream";
import type { useCompact } from "../chat/useCompact";
import type { useAppData } from "../useAppData";
import type { useThreadController } from "../useThreadController";
import type { ComposerProps } from "./Composer";

interface Args {
  controller: ReturnType<typeof useThreadController>;
  chat: Pick<ReturnType<typeof useChatStream>, "streamingMsgId" | "sendTurn" | "stop">;
  data: ReturnType<typeof useAppData>;
  thread?: ThreadRow;
  activeId: string | null;
  activeWsId: string | null;
  mode: ExecutionMode;
  cli: CliName;
  tier: TierName;
  draftInject: ComposerProps["draftInject"];
  disabled: boolean;
  compaction: ReturnType<typeof useCompact>;
  perform: (job: Promise<unknown>) => Promise<void>;
}

/** Nối ô soạn với thread đang mở hoặc bản nháp. Chỉ gọi khi đã có `data.settings`. */
export function composerProps({ controller, chat, data, thread, activeId, activeWsId, mode, cli, tier, draftInject, disabled, compaction, perform }: Args): ComposerProps {
  const onChangeCli: ComposerProps["onChangeCli"] = (c) => { if (thread) { void perform(controller.updateThreadPatch({ preferred_cli: c, preferred_model: "" })); } else { controller.setDraftCli(c); controller.setDraftModel(""); } };
  const busy = !!chat.streamingMsgId;
  const sessions = controller.activeDetail?.native_sessions ?? [];
  const version = [cli, busy, compaction.busy, thread?.preferred_model, ...sessions.map((s) => `${s.native_id}/${s.turn_count}/${s.ctx_tokens}`)].join(":");
  return {
    context: {
      threadId: activeId, activeCli: cli, version, busy, compactBusy: compaction.busy,
      onUse: onChangeCli, onCompact: (c) => void compaction.compact(c),
      onSettingsChanged: () => void perform(getOrchestratorSettings().then(data.setSettings)),
    },
    threadId: activeId, workspaceId: activeWsId, workspaces: data.workspaces, onSelectWorkspace: controller.setDraftWorkspaceId, draftInject,
    mode, cli, tier, model: thread ? (thread.preferred_model ?? "") : controller.draftModel,
    effort: (thread?.preferred_effort || controller.draftEffort || "medium") as "low" | "medium" | "high",
    models: data.models, settings: data.settings as ComposerProps["settings"],
    busy, disabled,
    onChangeMode: (m) => thread ? perform(controller.updateThreadPatch({ execution_mode: m })) : controller.setDraftMode(m),
    onChangeCli,
    onChangeTier: (t) => thread ? perform(controller.updateThreadPatch({ preferred_tier: t })) : controller.setDraftTier(t),
    onChangeModel: (m) => thread ? perform(controller.updateThreadPatch({ preferred_model: m })) : controller.setDraftModel(m),
    onChangeEffort: (e) => thread ? perform(controller.updateThreadPatch({ preferred_effort: e })) : controller.setDraftEffort(e),
    ensureThread: controller.ensureThreadForSend,
    onSend: async (id, req, attachments) => {
      await controller.waitForUpdates();
      if (!controller.isActiveThread(id)) return false;
      const ok = await chat.sendTurn(id, req, attachments);
      if (ok) perform(getThread(id).then((detail) => data.upsertThread(detail.thread)));
      return ok;
    },
    onStop: chat.stop,
  };
}
