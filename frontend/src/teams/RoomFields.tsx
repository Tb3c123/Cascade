import type { WorkspaceInfo } from "../api/types";

export function TextField({ label, value, onChange, placeholder, max = 60, required = true }:
  { label: string; value: string; onChange: (v: string) => void; placeholder?: string; max?: number; required?: boolean }) {
  return (
    <label className="field">
      {label}
      <input value={value} placeholder={placeholder} maxLength={max} required={required} onChange={(e) => onChange(e.target.value)} />
    </label>
  );
}

export function ProjectField({ label, workspaces, value, onChange }: { label: string; workspaces: WorkspaceInfo[]; value: string; onChange: (v: string) => void }) {
  return (
    <label className="field">
      {label}
      <select value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="">Không gắn Project</option>
        {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
      </select>
    </label>
  );
}
