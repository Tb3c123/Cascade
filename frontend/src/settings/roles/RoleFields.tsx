import type { RoleItem } from "../../api/roles";
import type { RoleDraft } from "./model";
import { PERMISSIONS, STAGES, cliOptionLabel, permissionHint, permissionLabel, stageLabel, rolesText as t, tierLabel } from "./text";

interface Props {
  draft: RoleDraft;
  isNew: boolean;
  onChange: (patch: Partial<RoleDraft>) => void;
}

const options = (labels: Record<string, string>) =>
  Object.entries(labels).map(([value, label]) => <option key={value} value={value}>{label}</option>);

/** Phần định danh, quyền và định tuyến CLI của một vai. */
export function RoleFields({ draft, isNew, onChange }: Props) {
  const text = (key: "id" | "name" | "aliases" | "when" | "description", label: string) => (
    <label className="role-field">{label}
      <input value={draft[key]} onChange={(e) => onChange({ [key]: e.target.value })} />
    </label>
  );
  return (
    <>
      <div className="role-pair">
        {isNew && text("id", t.id)}
        {text("name", t.name)}
        {text("aliases", t.aliases)}
        <label className="role-field">{t.stage}
          <select value={draft.stage} onChange={(e) => onChange({ stage: e.target.value as RoleItem["stage"] })}>
            {STAGES.map((s) => <option key={s} value={s}>{stageLabel[s]}</option>)}
          </select>
        </label>
      </div>
      {text("when", t.when)}
      {text("description", t.description)}
      <fieldset className="role-field role-perm">
        <legend>{t.permission}</legend>
        <div className="roles-scope">
          {PERMISSIONS.map((perm) => (
            <button key={perm} type="button" aria-pressed={draft.permission === perm} onClick={() => onChange({ permission: perm })}>
              {permissionLabel[perm]}
            </button>
          ))}
        </div>
        <small>{permissionHint[draft.permission]}</small>
      </fieldset>
      <div className="role-pair">
        <label className="role-field">{t.cli}
          <select value={draft.cli} onChange={(e) => onChange({ cli: e.target.value as RoleItem["cli"] })}>
            {options(cliOptionLabel)}
          </select>
        </label>
        <label className="role-field">{t.tier}
          <select value={draft.tier} onChange={(e) => onChange({ tier: e.target.value as RoleItem["tier"] })}>
            {options(tierLabel)}
          </select>
        </label>
      </div>
    </>
  );
}
