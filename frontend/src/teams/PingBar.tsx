import { memberLabel } from "./pingModel";
import type { usePing } from "./usePing";

/** Nút ping, chip máy đã chọn và danh sách gợi ý máy trong phòng. */
export function PingBar({ ping }: { ping: ReturnType<typeof usePing> }) {
  const { target, open, options, online, pick, toggle, clear } = ping;
  return (
    <div className="tm-mentions">
      <div className="tm-meta">
        <button type="button" className="btn ghost" aria-expanded={open} onClick={toggle}>@ Ping máy</button>
        {target && (
          <span className="tm-chip tm-auto">@{target.display_name}
            <button type="button" className="tm-x" aria-label={`Bỏ ping ${target.display_name}`} onClick={clear}>×</button>
          </span>
        )}
      </div>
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
