import { useEffect, useState } from "react";
import { type AgentLocal, type SkillItem, roomApi } from "../../api/roomIssues";

const CLIS = ["claude", "codex", "agy"] as const;
const TIERS = ["light", "balanced", "deep", "orchestrator"] as const;
const MODES = [["plan", "Plan"], ["edit", "Edit"], ["auto", "Auto"], ["turbo", "Turbo"]] as const;

/** Cấu hình chạy cục bộ: CLI, tier, chế độ, chỉ dẫn và Skills. */
export function AgentFields({ local, onChange }: { local: AgentLocal; onChange: (l: AgentLocal) => void }) {
  const [skills, setSkills] = useState<SkillItem[] | null>(null);
  const [query, setQuery] = useState("");
  useEffect(() => { roomApi.listSkills().then(setSkills).catch(() => setSkills([])); }, []);
  const set = (patch: Partial<AgentLocal>) => onChange({ ...local, ...patch });
  const needle = query.trim().toLowerCase();
  const shown = (skills ?? []).filter((s) => local.skills.includes(s.slug) || (needle && `${s.slug} ${s.summary}`.toLowerCase().includes(needle))).slice(0, 30);
  return <>
    <label className="field">CLI
      <select value={local.cli} onChange={(e) => set({ cli: e.target.value as AgentLocal["cli"] })}>
        {CLIS.map((c) => <option key={c} value={c}>{c}</option>)}
      </select>
    </label>
    <label className="field">Tier
      <select value={local.tier} onChange={(e) => set({ tier: e.target.value as AgentLocal["tier"] })}>
        {TIERS.map((t) => <option key={t} value={t}>{t}</option>)}
      </select>
    </label>
    <label className="field">Chế độ thực thi
      <select value={local.execution_mode} onChange={(e) => set({ execution_mode: e.target.value as AgentLocal["execution_mode"] })}>
        {MODES.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
      </select>
    </label>
    <label className="field">Chỉ dẫn riêng
      <textarea rows={3} maxLength={4000} value={local.instructions} onChange={(e) => set({ instructions: e.target.value })} />
    </label>
    <fieldset className="tm-skills">
      <legend>Skills ({local.skills.length} đã chọn)</legend>
      <input aria-label="Tìm skill" placeholder={skills ? "Gõ để tìm skill…" : "Đang tải skill…"} value={query} onChange={(e) => setQuery(e.target.value)} />
      {shown.map((s) => (
        <label key={s.slug} className="tm-check" title={s.summary}>
          <input type="checkbox" checked={local.skills.includes(s.slug)}
            onChange={(e) => set({ skills: e.target.checked ? [...local.skills, s.slug] : local.skills.filter((x) => x !== s.slug) })} />
          {s.slug}
        </label>
      ))}
    </fieldset>
  </>;
}
