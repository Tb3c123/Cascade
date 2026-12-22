import type { ModelCatalog, OrchestratorSettings } from "../api";
import type { UsageBreakdown } from "../api/workspace";
import { cliLabel } from "../shared/format";
import type { ConnDraft } from "./ConnectionsEditor";

export const fmtTok = (n: number) =>
  n >= 1_000_000 ? `${(n / 1_000_000).toFixed(2)}M` : n >= 1_000 ? `${(n / 1_000).toFixed(1)}K` : String(n);
export const fmtUsd = (micro: number) => (micro > 0 ? `$${(micro / 1_000_000).toFixed(2)}` : "—");

interface Props {
  draft: OrchestratorSettings;
  models: ModelCatalog;
  conn: ConnDraft;
  usage: UsageBreakdown | null;
  onJump: (tab: "guard" | "tiers" | "connections" | "mcp") => void;
}

export function SettingsOverview({ draft, models, conn, usage, onJump }: Props) {
  const totalModels = models.agy.length + models.claude.length + models.codex.length;
  const notifOk = typeof Notification !== "undefined" && Notification.permission === "granted";
  const readyConns = Number(Boolean(conn.stitchMasked)) + Number(conn.kbConfigured) + Number(notifOk);
  const g = draft.context_guard;
  const totalRuns = (usage?.by_cli ?? []).reduce((s, r) => s + r.runs, 0);
  const totalTok = (usage?.by_cli ?? []).reduce((s, r) => s + r.input_tokens + r.output_tokens, 0);

  return (
    <div>
      <div className="set-kpi-grid">
        <button type="button" className="set-kpi" onClick={() => onJump("guard")}>
          <span>Thứ tự CLI xoay vòng</span>
          <b>{draft.rotation_order.map((c) => cliLabel(c)).join(" → ")}</b>
          <small>Effort tối đa Auto: {draft.auto_max_effort}</small>
        </button>
        <button type="button" className="set-kpi" onClick={() => onJump("tiers")}>
          <span>Model đang nạp</span>
          <b>{totalModels} model</b>
          <small>agy {models.agy.length} · claude {models.claude.length} · codex {models.codex.length}</small>
        </button>
        <button type="button" className="set-kpi" onClick={() => onJump("connections")}>
          <span>Kết nối sẵn sàng</span>
          <b>{readyConns} / 3</b>
          <small>Stitch · Kanboard · Thông báo</small>
        </button>
        <button type="button" className="set-kpi" onClick={() => onJump("guard")}>
          <span>Bảo vệ ngữ cảnh</span>
          <b>{g.warn_turns} / {g.rollover_turns} lượt</b>
          <small>Tự Wrap-up: {draft.auto_wrap_up !== false ? "Bật" : "Tắt"} · token chỉ nhắc</small>
        </button>
      </div>
      <section className="settings-card">
        <div className="usage-head">
          <h3 className="card-title" style={{ margin: 0 }}>Tổng tiêu hao usage (tất cả lượt đã ghi)</h3>
          <span className="dim num" style={{ fontSize: "var(--fs-xs)", color: "var(--text-3)" }}>
            {totalRuns} lượt · {fmtTok(totalTok)} token
          </span>
        </div>
        {!usage?.by_cli.length ? (
          <p className="ov-empty">Chưa có dữ liệu usage.</p>
        ) : (
          <div className="usage-table-wrap">
            <table className="usage-table">
              <thead>
                <tr><th>CLI</th><th className="num">Lượt</th><th className="num">Token vào</th><th className="num">Token ra</th><th className="num">Chi phí</th></tr>
              </thead>
              <tbody>
                {usage.by_cli.map((r) => (
                  <tr key={r.cli}>
                    <td><span className={`dot c-${r.cli}`} style={{ display: "inline-block", marginRight: 6 }} />{cliLabel(r.cli)}</td>
                    <td className="num">{r.runs}</td>
                    <td className="num">{fmtTok(r.input_tokens)}</td>
                    <td className="num">{fmtTok(r.output_tokens)}</td>
                    <td className="num">{fmtUsd(r.cost_micro_usd)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </section>
    </div>
  );
}
