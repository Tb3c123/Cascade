import type { RoleItem } from "../../api/roles";
import { RoleFields } from "./RoleFields";
import { type RoleDraft, canDelete, canReset, draftError, splitList, utf8Bytes } from "./model";
import { rolesText as t } from "./text";

interface Props {
  draft: RoleDraft;
  isNew: boolean;
  items: RoleItem[];
  maxBytes: number;
  busy: boolean;
  workspaceId: string;
  onChange: (patch: Partial<RoleDraft>) => void;
  onSave: () => void;
  onReset: (role: RoleItem) => void;
  onDelete: (role: RoleItem) => void;
}

export function RoleEditor(p: Props) {
  const { draft, onChange } = p;
  const role = p.isNew ? undefined : p.items.find((r) => r.id === draft.id);
  const bytes = utf8Bytes(draft.prompt);
  const over = bytes > p.maxBytes;
  const invalid = draftError(draft, p.items, p.isNew, p.maxBytes);
  const skills = splitList(draft.skills);

  return (
    <form className="role-editor" onSubmit={(e) => { e.preventDefault(); if (!invalid && !p.busy) p.onSave(); }}>
      <div className="role-editor-head">
        <h3>{p.isNew ? t.newRole : `${draft.name} (${draft.id})`}</h3>
        <button type="button" className="switch-wrap" role="switch" aria-checked={draft.enabled}
          onClick={() => onChange({ enabled: !draft.enabled })}>
          <span className="switch" />{draft.enabled ? t.enabled : t.disabled}
        </button>
      </div>
      <RoleFields draft={draft} isNew={p.isNew} onChange={onChange} />
      <label className="role-field">{t.skills}
        <input value={draft.skills} onChange={(e) => onChange({ skills: e.target.value })} />
      </label>
      {!!skills.length && <div className="role-chips">{skills.map((s) => <code key={s}>{s}</code>)}</div>}
      <label className="role-field">
        <span className="role-prompt-head">
          {t.prompt}
          <span className={`role-bytes${over ? " over" : ""}`}>{bytes} / {p.maxBytes} B</span>
        </span>
        <textarea value={draft.prompt} aria-invalid={over} spellCheck={false} onChange={(e) => onChange({ prompt: e.target.value })} />
      </label>
      {invalid && <p className="roles-msg err">{invalid}</p>}
      <div className="role-actions">
        {role && canDelete(role, p.workspaceId) && (
          <button type="button" className="btn ghost role-danger" disabled={p.busy} onClick={() => p.onDelete(role)}>{t.remove}</button>
        )}
        {role && canReset(role, p.workspaceId) && (
          <button type="button" className="btn ghost roles-outline" disabled={p.busy} onClick={() => p.onReset(role)}>{t.resetOne}</button>
        )}
        <button type="submit" className="btn primary" aria-busy={p.busy} disabled={p.busy || !!invalid}>{t.save}</button>
      </div>
    </form>
  );
}
