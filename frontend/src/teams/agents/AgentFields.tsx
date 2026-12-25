import { useEffect, useState } from "react";
import { type AgentLocal, type SkillItem, roomApi } from "../../api/roomIssues";
import { applyAutoClaim, clampDailyLimit, modeLocked } from "./agentRules";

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
        {MODES.map(([k, l]) => <option key={k} value={k} disabled={modeLocked(k, local.auto_claim)}>{l}</option>)}
      </select>
    </label>
    <label className="tm-check">
      <input type="checkbox" checked={!!local.auto_claim} onChange={(e) => onChange(applyAutoClaim({ ...local, auto_claim: e.target.checked }))} />
      Tự động nhận việc (Auto-claim)
    </label>
    {local.auto_claim && <p className="tm-warn">Chỉ chạy chế độ Plan hoặc Edit; bật là tin nội dung từ Host này.</p>}
    <label className="field">Trần lượt / 24h
      <input type="number" min={1} max={100} step={1} disabled={!local.auto_claim} value={local.daily_limit || ""}
        onChange={(e) => set({ daily_limit: Number(e.target.value) })} onBlur={() => set({ daily_limit: clampDailyLimit(local.daily_limit) })} />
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
