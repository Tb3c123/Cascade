import { shortTokens } from "./model";
import { ctxText } from "./text";
import type { ContextGroups } from "./types";

interface Row {
  name: string;
  meta: string;
  tokens?: number;
}

const meta = (...parts: (string | undefined)[]) => parts.filter(Boolean).join(" · ");

function rowsOf(g: ContextGroups): [keyof ContextGroups, Row[]][] {
  return [
    ["mcp", g.mcp.map((i) => ({ name: i.name, meta: meta(i.server, i.source, i.note), tokens: i.tokens }))],
    ["skills", g.skills.map((i) => ({ name: i.name, meta: meta(i.source, i.note), tokens: i.tokens }))],
    ["plugins", g.plugins.map((i) => ({ name: i.name, meta: ctxText.pluginCounts(i.skills_count, i.mcp_count) }))],
    ["memory", g.memory.map((i) => ({ name: i.name, meta: meta(i.path, i.loaded ? undefined : ctxText.notLoaded, i.note), tokens: i.tokens }))],
    ["deferred", g.deferred.map((i) => ({ name: i.name, meta: meta(i.server), tokens: i.tokens }))],
  ];
}

/** 5 nhóm thu gọn: công cụ, kỹ năng, plugin, memory và phần chờ nạp. */
export function DetailGroups({ groups }: { groups: ContextGroups }) {
  return (
    <div className="ctxi-groups">
      {rowsOf(groups).map(([key, rows]) => {
        const total = rows.reduce((sum, r) => sum + (r.tokens ?? 0), 0);
        return (
          <details key={key}>
            <summary>
              <span>{`${ctxText.groups[key]} (${rows.length})`}</span>
              <span>{total > 0 ? shortTokens(total) : ""}</span>
            </summary>
            <ul>
              {rows.length === 0 && <li className="ctxi-muted">{ctxText.empty}</li>}
              {rows.map((r, i) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: Tên có thể trùng giữa các nguồn.
                <li key={i}>
                  <span className="ctxi-item">{r.name}{r.meta && <small>{r.meta}</small>}</span>
                  {r.tokens !== undefined && <span>{shortTokens(r.tokens)}</span>}
                </li>
              ))}
            </ul>
          </details>
        );
      })}
    </div>
  );
}
