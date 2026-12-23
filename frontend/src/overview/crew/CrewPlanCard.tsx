import type { CrewAction, CrewSnapshot } from "./crewApi";
import { shortRole } from "./crewModel";

interface Props {
  crew: CrewSnapshot;
  busy: boolean;
  onAction: (action: CrewAction) => void;
}

export function CrewPlanCard({ crew, busy, onAction }: Props) {
  const { session, members } = crew;
  if (session.status === "active") {
    return (
      <div className="cw-bar">
        <span title={session.title}>{session.title}</span>
        <button type="button" className="btn sm cw-outline" disabled={busy} onClick={() => onAction("done")}>Hoàn tất phiên</button>
      </div>
    );
  }
  if (session.status !== "proposed") return null;
  const quota = session.est_quota_pct;
  const heavy = quota !== undefined && quota > 15;
  return (
    <section className="cw-plan" aria-label="Kế hoạch phân bổ">
      <span className="cw-tag">Kế hoạch phân bổ · chờ duyệt</span>
      <h3>{session.title}</h3>
      {session.reason && <p>{session.reason}</p>}
      <span className={`cw-quota${heavy ? " warn" : ""}`}>
        Ước lượng: {quota !== undefined && `~${Math.round(quota)}% quota 5h · `}tối đa {session.est_rounds} vòng
      </span>
      {heavy && <p className="cw-quotanote">Tốn hơn 15% quota: cân nhắc hạ về Orchestrator.</p>}
      <p>{members.length} thành viên</p>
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
      <div className="cw-actions">
        <button type="button" className="btn sm primary" disabled={busy} onClick={() => onAction("approve")}>Duyệt &amp; Chạy</button>
        <button type="button" className="btn sm cw-outline" disabled={busy} onClick={() => onAction("cancel")}>Hạ về Orchestrator</button>
      </div>
    </section>
  );
}
