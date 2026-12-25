import { MAX_MENTIONS } from "./mention";
import type { useMention } from "./useMention";

/** Chip Agent đã chọn, nút gọi Agent và danh sách gợi ý. */
export function MentionBar({ mention }: { mention: ReturnType<typeof useMention> }) {
  const { chosen, open, options, pick, toggle, remove } = mention;
  const full = chosen.length >= MAX_MENTIONS;
  return (
    <div className="tm-mentions">
      <div className="tm-meta">
        <button type="button" className="btn ghost" aria-expanded={open} onClick={toggle}>@ Gọi Agent</button>
        {chosen.map((a) => (
          <span key={a.id} className="tm-chip tm-auto">@{a.name}
            <button type="button" className="tm-x" aria-label={`Bỏ chọn ${a.name}`} onClick={() => remove(a.id)}>×</button>
          </span>
        ))}
      </div>
      {open && (
        <ul className="tm-suggest" aria-label="Gợi ý Agent">
          {options.map((a) => (
            <li key={a.id}><button type="button" onClick={() => pick(a)}><b>@{a.name}</b> <span className="tm-muted">{a.role} · {a.cli_label}</span></button></li>
          ))}
          {options.length === 0 && <li className="tm-muted">{full ? `Tối đa ${MAX_MENTIONS} Agent mỗi bình luận.` : "Không có Agent phù hợp."}</li>}
        </ul>
      )}
    </div>
  );
}
