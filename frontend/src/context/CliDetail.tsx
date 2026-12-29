import { DetailGroups } from "./DetailGroups";
import { footLines, shortTokens, sourceLabel, toneOf } from "./model";
import { ctxText } from "./text";
import type { ContextCliDetail } from "./types";

/** Phần bung "Chi tiết": nguồn số, bảng phân rã 2 cột, 5 nhóm và chân thẻ. */
export function CliDetail({ d }: { d: ContextCliDetail }) {
  const b = d.breakdown;
  const rows = b?.categories ?? [];
  const free = d.used === null || rows.some((c) => toneOf(c.kind) === "free") ? null : Math.max(0, d.window - d.used);
  return (
    <div className="ctxi-detail">
      <span className="ctxi-source">{sourceLabel(d)}{b?.scaled ? ` · ${ctxText.scaled}` : ""}</span>
      {rows.length === 0 ? <p className="ctxi-muted">{ctxText.noBreakdown}</p> : (
        <ul className="ctxi-legend">
          {rows.map((c) => (
            <li key={`${c.kind}:${c.label}`}>
              <i className={`t-${toneOf(c.kind)}`} aria-hidden="true" />
              <span>{c.label}</span>
              <b>{c.tokens === null ? "—" : shortTokens(c.tokens)}</b>
            </li>
          ))}
          {free !== null && <li><i className="t-free" aria-hidden="true" /><span>{ctxText.free}</span><b>{shortTokens(free)}</b></li>}
        </ul>
      )}
      <DetailGroups groups={d.groups} />
      {d.note && <p className="ctxi-muted">{d.note}</p>}
      {footLines(d, Math.floor(Date.now() / 1000)).map((line) => <p key={line} className="ctxi-muted">{line}</p>)}
    </div>
  );
}
