import { memberLabel } from "./pingModel";
import type { usePing } from "./usePing";

/** Chip máy đã chọn và danh sách gợi ý; mở bằng nút `@` của ô soạn hoặc gõ `@`. */
export function PingBar({ ping }: { ping: ReturnType<typeof usePing> }) {
  const { target, open, options, online, pick, clear } = ping;
  if (!target && !open) return null;
  return (
    <div className="tm-mentions">
      {target && (
        <div className="tm-meta">
          <span className="tm-chip tm-auto">@{target.display_name}
            <button type="button" className="tm-x" aria-label={`Bỏ ping ${target.display_name}`} onClick={clear}>×</button>
          </span>
        </div>
      )}
      {open && (
        <ul className="tm-suggest" aria-label="Gợi ý máy">
          {options.map((m) => (
            <li key={m.id}>
              <button type="button" onClick={() => pick(m)}>
                <b>@{memberLabel(m)}</b> <span className="tm-muted">{online.includes(m.id) ? "Trực tuyến" : "Ngoại tuyến"}</span>
              </button>
            </li>
          ))}
          {options.length === 0 && <li className="tm-muted">Không có máy nào phù hợp.</li>}
        </ul>
      )}
    </div>
  );
}
