import type { McpCli, McpExternal, McpStatus } from "./api";
import { externalClash, type Pill, probePill, staticPill } from "./compatModel";
import { compatVi as t } from "./text";

interface Props {
  id: string;
  item: McpStatus;
  clis: McpCli[];
  external: McpExternal[] | undefined;
}

const badge = (p: Pill) => <span className={`mcp-badge ${p.tone}`}>{p.text}</span>;

/** Hai pill tách bạch (kiểm tra tĩnh, chạy thử) và nhãn env đã mã hóa. */
export function McpCompatBadges({ id, item, clis, external }: Props) {
  const fixed = staticPill(item, externalClash(id, clis, external));
  return (
    <div className="mcp-badges">
      {fixed && badge(fixed)}
      {badge(probePill(item.last_probe))}
      {(item.has_env || item.env_encrypted) && <span className="mcp-envtag">🔒 {t.encrypted}</span>}
    </div>
  );
}
