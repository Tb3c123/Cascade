import type { CliName, TierName } from "../../api";
import { cliLabel } from "../../shared/format";
import { vi } from "../../shared/vi";
import { type EditorProps, TIERS } from "../editorShared";

const CLIS: CliName[] = ["agy", "claude", "codex"];

export function RoleRouteEditor({ draft, onChange }: EditorProps) {
  const set = (role: string, patch: Partial<{ cli: CliName; tier: TierName }>) =>
    onChange({ ...draft, role_routes: { ...draft.role_routes, [role]: { ...draft.role_routes[role], ...patch } } });
  const roles = Object.keys(draft.role_routes).sort();
  return (
    <div>
      {roles.length === 0 && <div className="empty">{vi.sidebar.emptyThreads}</div>}
      {roles.map((role) => {
        const r = draft.role_routes[role];
        return (
          <div key={role} className="pop-row" style={{ gridTemplateColumns: "1fr 90px 110px", alignItems: "center" }}>
            <span style={{ overflow: "hidden", textOverflow: "ellipsis" }}>{role}</span>
            <select
              aria-label={`${role} ${vi.composer.cli}`}
              value={r.cli}
              onChange={(e) => set(role, { cli: e.target.value as CliName })}
            >
              {CLIS.map((c) => (
                <option key={c} value={c}>
                  {cliLabel(c)}
                </option>
              ))}
            </select>
            <select
              aria-label={`${role} ${vi.composer.tier}`}
              value={r.tier}
              onChange={(e) => set(role, { tier: e.target.value as TierName })}
            >
              {TIERS.map((t) => (
                <option key={t} value={t}>
                  {vi.tierNames[t]}
                </option>
              ))}
            </select>
          </div>
        );
      })}
    </div>
  );
}
