import type { RoleItem } from "../../api/roles";
import { groupByStage } from "./model";
import { cliOptionLabel, permissionLabel, stageLabel, rolesText as t } from "./text";

interface Props {
  items: RoleItem[];
  selectedId: string;
  onSelect: (role: RoleItem) => void;
}

export function RoleList({ items, selectedId, onSelect }: Props) {
  return (
    <nav className="roles-panel roles-list" aria-label={t.list(items.length)}>
      <div className="roles-list-head">{t.list(items.length)}</div>
      {groupByStage(items).map(([stage, group], i) => (
        <section key={stage}>
          <h3>{i + 1}. {stageLabel[stage]}</h3>
          {!group.length && <p className="roles-none">{t.emptyStage}</p>}
          {group.map((r) => (
            <button key={r.id} type="button" className={`role-row${r.enabled ? "" : " off"}`}
              aria-current={r.id === selectedId ? "true" : undefined} onClick={() => onSelect(r)}>
              <span className="role-row-main">
                <strong>{r.name}</strong>
                <code>@{r.aliases[0] ?? r.id}</code>
              </span>
              <span className="role-row-tags">
                {r.overridden && <span className="role-override">{t.overridden}</span>}
                {!r.enabled && <span className="role-pill">{t.off}</span>}
                <span className={`role-cli c-${r.cli}`}>{cliOptionLabel[r.cli]}</span>
                <span className={`role-pill perm-${r.permission}`}>{permissionLabel[r.permission]}</span>
              </span>
            </button>
          ))}
        </section>
      ))}
    </nav>
  );
}
