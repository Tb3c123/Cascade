import type { CliPref, TierName } from "../api/types";
import type { useChatStream } from "./useChatStream";

interface Ctx {
  chat: Pick<ReturnType<typeof useChatStream>, "streamingMsgId" | "sendTurn">;
  activeId: string | null;
  busy: boolean;
  cli: CliPref;
  tier: TierName;
  perform: (job: Promise<unknown>) => unknown;
}

/** Gửi một tin soạn sẵn vào chat đang mở (trả lời câu hỏi, nhờ rebase); đang bận thì trả `false`. */
export const textSender = ({ chat, activeId, busy, cli, tier, perform }: Ctx) => (content: string, via: CliPref = cli) => {
  if (!activeId || chat.streamingMsgId || busy) return Promise.resolve(false);
  const sent = chat.sendTurn(activeId, { content, cli: via, tier, auto_failover: true });
  void perform(sent);
  return sent;
};
