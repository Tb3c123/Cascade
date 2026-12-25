import type { CrewAction, CrewCliQuota, CrewSnapshot } from "./crewApi";
import { isRunning } from "./crewLog";
import { shortRole } from "./crewModel";

interface Props {
  crew: CrewSnapshot;
  busy: boolean;
  onAction: (action: CrewAction) => void;
}

const fmtLeft = (used: number | null, label: string) => (used === null ? `${label}: không rõ` : `${label}: còn ${Math.max(0, Math.round(100 - used))}%`);

function quotaText(q: CrewCliQuota): string {
  if (q.h5_used_pct === null && q.week_used_pct === null) return `${q.cli}: không rõ quota`;
  const parts = [fmtLeft(q.h5_used_pct, "5h")];
  if (q.week_used_pct !== null) parts.push(fmtLeft(q.week_used_pct, "tuần"));
  if (q.cooldown_until) parts.push("cooldown");
  else if (q.stale) parts.push("số cũ");
  return `${q.cli}: ${parts.join(" · ")}`;
}

export function CrewPlanCard({ crew, busy, onAction }: Props) {
  const { session, members } = crew;
  if (session.status === "active") {
    const running = members.filter((m) => isRunning(m, true)).length;
    return (
      <div className="cw-bar">
        <span title={session.title}>{session.title}</span>
        {running > 0 && <em className="cw-running">● {running} ghế đang chạy</em>}
        <button type="button" className="btn sm cw-outline" disabled={busy} onClick={() => onAction("done")}>Đóng phiên</button>
      </div>
    );
  }
  if (session.status !== "proposed") return null;
  const quotas = crew.cli_quotas ?? [];
  const hasWarn = quotas.some((q) => q.over_threshold || q.cooldown_until !== null);
  return (
    <section className="cw-plan" aria-label="Kế hoạch phân bổ">
      <div className="cw-planhead">
        <span className="cw-tag">Đề xuất phân bổ · chờ duyệt qua chat</span>
        <button type="button" className="cw-dismiss" aria-label="Đóng đề xuất này" title="Đóng đề xuất này" disabled={busy} onClick={() => onAction("cancel")}>×</button>
      </div>
      <h3>{session.title}</h3>
      {session.reason && <p>{session.reason}</p>}
      <div className="cw-quotalist">
        <span className="cw-quota">Tối đa {session.est_rounds} vòng · {members.length} thành viên</span>
        {quotas.map((q) => (
          <span key={q.cli} className={`cw-quota${q.over_threshold || q.cooldown_until ? " warn" : ""}`}>
            {quotaText(q)}
          </span>
        ))}
      </div>
      {hasWarn && <p className="cw-quotanote">CLI sắp chạm ngưỡng xoay hoặc đang cooldown: cân nhắc nhắn trong chat để đổi CLI hoặc làm theo cách khác.</p>}
      <div className="cw-tablewrap">
        <table>
          <thead>
            <tr><th>Tên</th><th>Role</th><th>CLI</th><th>Worktree</th></tr>
          </thead>
          <tbody>
            {members.map((m) => (
              <tr key={m.id}>
                <td><b>{m.name}</b></td>
                <td>{shortRole(m.role)}</td>
                <td className={`cw-${m.cli} cw-clitext`}>{m.cli}</td>
                <td className="cw-branch">{m.worktree_branch ?? "—"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="cw-hint">Trả lời trong khung chat để duyệt (vd: “duyệt”), điều chỉnh ghế hoặc yêu cầu làm cách khác.</p>
    </section>
  );
}
