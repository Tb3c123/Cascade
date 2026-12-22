import { useEffect, useState } from "react";
import type { CliSessionRow } from "../api/types";
import { formatTokens } from "../shared/format";
import { IconAlert } from "../shared/icons";
import { vi } from "../shared/vi";
import { coldContext } from "./coldContext";

const nowSec = () => Math.floor(Date.now() / 1000);

interface Props { session?: CliSessionRow; disabled: boolean; onRollover: () => void }

/** Nhắc trước khi gửi vào phiên claude lớn đã nghỉ lâu. Không chặn việc gửi. */
export function ColdContextHint({ session, disabled, onRollover }: Props) {
  const [now, setNow] = useState(nowSec);
  const [kept, setKept] = useState<number | null>(null);
  useEffect(() => {
    const timer = setInterval(() => setNow(nowSec()), 60_000);
    return () => clearInterval(timer);
  }, []);
  const cold = coldContext(session, now);
  if (!cold || disabled || kept === session?.updated_at) return null;
  return (
    <div className="guard-banner warn cold-hint" role="status">
      <IconAlert />
      <span style={{ flex: "1 1 220px" }}>{vi.context.cold(cold.rest, formatTokens(cold.tokens))}</span>
      <button type="button" className="btn outline" onClick={onRollover}>{vi.context.coldNew}</button>
      <button type="button" className="btn ghost" onClick={() => setKept(session?.updated_at ?? null)}>{vi.context.coldKeep}</button>
    </div>
  );
}
