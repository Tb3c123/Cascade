import type { MessageRow } from "../../api/types";
import { cliLetter, formatTime } from "../../shared/format";

export function AiHead({ msg, modelLabel }: { msg: MessageRow; modelLabel?: string }) {
  const cli = msg.cli ?? "agy";
  return (
    <div className="msg-head">
      <span className="avatar">{cliLetter(cli)}</span>
      <b>{cli}</b>
      {modelLabel && <span>{modelLabel}</span>}
      <time className="num">{formatTime(msg.created_at)}</time>
    </div>
  );
}
