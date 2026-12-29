import { aiPolicyLabel, memberStatus, presenceLabel } from "./ai/model";
import { mentionName } from "./pingModel";
import type { usePing } from "./usePing";

/** Chip đích đã chọn và danh sách gợi ý (mỗi máy: nhắn người hoặc giao AI); mở bằng nút `@` hoặc gõ `@`. */
export function PingBar({ ping }: { ping: ReturnType<typeof usePing> }) {
  const { target, targetKind, open, options, active, online, pick, clear } = ping;
  if (!target && !open) return null;
  return (
    <div className="tm-mentions">
      {target && (
        <div className="tm-meta">
          <span className="tm-chip tm-auto">@{mentionName(target.display_name, targetKind)}
            <button type="button" className="tm-x" aria-label={`Bỏ ping ${target.display_name}`} onClick={clear}>×</button>
          </span>
          <span className="tm-muted">{targetKind === "ai" ? `Giao AI làm · ${aiPolicyLabel(target)}` : `Nhắn người · ${presenceLabel(target, online)}`}</span>
        </div>
      )}
      {open && (
        <ul className="tm-suggest tm-targets" aria-label="Gợi ý máy">
          {options.map((o, i) => (
            <li key={`${o.member.id}:${o.kind}`} ref={i === active ? (el) => el?.scrollIntoView({ block: "nearest" }) : undefined}>
              <button type="button" className={i === active ? "tm-active" : undefined} onClick={() => pick(o)}>
                <b>@{mentionName(o.member.display_name, o.kind)}</b> · {o.kind === "ai" ? "Giao AI làm" : "Nhắn người"}{" "}
                <span className="tm-muted">{o.member.device_label} · </span>
                <span className={`ai-tag ${o.kind === "ai" ? (o.member.ai_mode ?? "manual") : memberStatus(o.member, online)}`}>{o.kind === "ai" ? aiPolicyLabel(o.member) : presenceLabel(o.member, online)}</span>
              </button>
            </li>
          ))}
          {options.length === 0 && <li className="tm-muted">Không có máy nào phù hợp.</li>}
        </ul>
      )}
    </div>
  );
}
