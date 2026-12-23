import type { CrewCli, CrewSnapshot } from "./crewApi";

const CLIS: CrewCli[] = ["claude", "agy", "codex"];

/** 850 → "850", 44200 → "44K", 1280000 → "1.3M". */
export function formatTokens(n: number): string {
  if (n < 1000) return String(n);
  const thousands = Math.round(n / 1000);
  return thousands < 1000 ? `${thousands}K` : `${(n / 1_000_000).toFixed(1)}M`;
}

export function CrewUsageBar({ crew }: { crew: CrewSnapshot }) {
  const { session, usage } = crew;
  const total = (usage?.input_tokens ?? 0) + (usage?.output_tokens ?? 0);
  const cost = usage?.cost_usd ?? 0;
  const quota = session.est_quota_pct;
  const byCli = CLIS.map((cli) => ({ cli, data: usage?.by_cli.find((u) => u.cli === cli) }));

  return (
    <section className="cw-usage" aria-label="Usage phiên">
      <div className="cw-usagerow">
        <div className="cw-usagetotal">
          <span><i className={`cw-usagedot${session.status === "active" ? " live" : ""}`} />Usage phiên</span>
          <span>{formatTokens(total)} tok</span>
          <span className="cw-usagedim">· {usage?.runs ?? 0} lượt</span>
          {cost > 0 && <span>· ${cost.toFixed(2)}</span>}
          {quota !== undefined && (
            <span className={quota > 15 ? "cw-usagewarn" : "cw-usagedim"}>· dự kiến ~{Math.round(quota)}%</span>
          )}
        </div>
        <div className="cw-usagepills">
          {byCli.map(({ cli, data }) => (
            <span key={cli} className={`cw-usagepill cw-${cli}`}>
              <i className="cw-dot" />
              {cli} {data ? `${data.runs} · ${formatTokens(data.tokens)}` : "0"}
            </span>
          ))}
        </div>
      </div>
      <div className="cw-usageprog" aria-hidden="true">
        {total > 0 && byCli.map(({ cli, data }) =>
          data && data.tokens > 0 ? <i key={cli} className={`cw-${cli}`} style={{ width: `${(data.tokens / total) * 100}%` }} /> : null,
        )}
      </div>
    </section>
  );
}
