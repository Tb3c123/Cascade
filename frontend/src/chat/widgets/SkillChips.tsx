import type { MessageSkill } from "../../shared/observability";
import { viLive } from "../../shared/vi.live";
import "./skillChips.css";

/** Chip đặc = đã đọc thật; chip viền mảnh = được giao. */
export function SkillChips({ skills }: { skills: MessageSkill[] }) {
  if (!skills.length) return null;
  return (
    <ul className="skill-chips" aria-label={viLive.skills}>
      {skills.map((s) => {
        const source = viLive.source[s.source] ?? s.source;
        const state = s.kind === "read" ? viLive.read : viLive.assigned;
        return (
          <li key={`${s.source}-${s.plugin_id ?? ""}-${s.slug}`} className={`skill-chip ${s.kind}`}
            title={`${state} · ${source}${s.plugin_id ? ` (${s.plugin_id})` : ""} · ${s.slug}`}>
            <span className="skill-name">{s.slug}</span>
            <small>{source}</small>
            <span className="sr-only">{state}</span>
          </li>
        );
      })}
    </ul>
  );
}
