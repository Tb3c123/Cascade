import { stopLocalAi } from "./api";
import type { AiPolicyState } from "./useAiPolicy";

const PRESENCE = [["online", "Trực tuyến"], ["away", "Vắng mặt"], ["busy", "Bận"]] as const;

function Meter({ label, value, max }: { label: string; value: number; max: number }) {
  return (
    <label className="ai-meter">
      <span>{label}: {value}/{max}</span>
      <progress value={Math.min(value, max)} max={max} className={value >= max ? "full" : undefined} />
    </label>
  );
}

/** Chính sách AI cục bộ và phanh cứng; chỉ áp cho máy đang mở giao diện. */
export function AiPolicyPanel({ policy }: { policy: AiPolicyState }) {
  const { data, busy, error, save, setData, run } = policy;
  if (!data) return null;
  const { policy: p, usage } = data;
  const togglePause = () => {
    // Tạm dừng đi qua ai-stop để hủy luôn lượt đang chạy; bỏ tạm dừng thì hỏi lại.
    if (!p.paused) void run(async () => setData(await stopLocalAi()));
    else if (window.confirm("Bỏ tạm dừng AI trên máy này?")) save({ paused: false });
  };
  return (
    <section className="tm-panel" aria-label="Chính sách AI cục bộ">
      <h3>Chính sách AI cục bộ</h3>
      {error && <p role="alert" className="tm-error">{error}</p>}
      <div className="ai-seg" role="group" aria-label="Trạng thái hiện diện">
        {PRESENCE.map(([id, label]) => (
          <button type="button" key={id} className={`btn tm-outline ${id}`} aria-pressed={p.presence === id} disabled={busy} onClick={() => save({ presence: id })}>{label}</button>
        ))}
      </div>
      <button type="button" role="switch" aria-checked={p.away_plan} className="ai-switch" disabled={busy} onClick={() => save({ away_plan: !p.away_plan })}>
        <span className="switch" aria-hidden="true" />Away Auto-Plan (Claude chỉ đọc)
      </button>
      <button type="button" role="switch" aria-checked={p.paused} className="ai-switch" disabled={busy} onClick={togglePause}>
        <span className="switch" aria-hidden="true" />Tạm dừng AI trên máy này
      </button>
      <Meter label="Ngân sách 24h" value={usage.used_24h} max={usage.daily_budget} />
      <Meter label="Lỗi liên tiếp" value={usage.fail_streak} max={2} />
    </section>
  );
}
