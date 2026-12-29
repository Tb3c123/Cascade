import type { Presence, RoomWsEvent } from "../../api/rooms";
import type { RoomEntry } from "../TeamsView";
import { useAction } from "../useAction";
import { haltRoom, resumeRoom, stopLocalAi } from "./api";
import type { AiPolicyState } from "./useAiPolicy";

interface Props {
  room: RoomEntry; policy: AiPolicyState; apply: (ev: RoomWsEvent) => void;
  /** `undefined` = chưa biết hoặc Host bản cũ: chỉ dừng được AI máy này. */
  halted?: number | null; haltedBy?: string | null;
}

/** Thanh đầu phòng: Presence, tự lập kế hoạch khi vắng, số lượt 24h và Kill Switch. */
export function AiControlBar({ room, policy, apply, halted, haltedBy }: Props) {
  // Khóa riêng: đang lưu cấu hình vẫn bấm dừng được.
  const { busy, error, run } = useAction();
  const { data } = policy;
  const roomWide = halted !== undefined;
  const stop = () => void run(async () => {
    const jobs: Promise<void>[] = [];
    if (roomWide) jobs.push(haltRoom(room).then((r) => apply({ type: "ai_halted", ...r })));
    // Host tự dừng lượt của mình khi nhận ai-halt; máy Member phải dừng tại chỗ để khỏi chờ vòng kéo.
    if (room.joinedId || !roomWide) jobs.push(stopLocalAi().then(policy.setData));
    const failed = (await Promise.allSettled(jobs)).find((r) => r.status === "rejected");
    if (failed) throw failed.reason;
  });
  const resume = () => {
    if (!window.confirm("Bỏ dừng AI cho cả phòng? Các máy đang bật tự lập kế hoạch có thể chạy lại.")) return;
    void run(async () => apply({ type: "ai_halted", ...(await resumeRoom(room)) }));
  };

  return (
    <div className="ai-bar">
      {data && (
        <div className="ai-controls">
          <select className={`ai-pill ${data.policy.presence}`} aria-label="Trạng thái của máy này" value={data.policy.presence} disabled={policy.busy}
            onChange={(e) => policy.save({ presence: e.target.value as Presence })}>
            <option value="online">Trực tuyến</option>
            <option value="away">Vắng mặt</option>
            <option value="busy">Bận</option>
          </select>
          <button type="button" role="switch" aria-checked={data.policy.away_plan} className="ai-switch" disabled={policy.busy}
            onClick={() => policy.save({ away_plan: !data.policy.away_plan })}>
            <span className="switch" aria-hidden="true" />Tự lập kế hoạch khi vắng
          </button>
          <span className="ai-count">{data.usage.used_24h}/{data.usage.daily_budget} lượt 24h</span>
          {data.policy.paused && <span className="ai-count ai-warn">Máy này đang tạm dừng AI (bỏ ở tab Máy & Git)</span>}
        </div>
      )}
      {!halted && (
        <div className="ai-killbox">
          <button type="button" className="btn ai-kill" disabled={busy} onClick={stop} title={roomWide ? "Máy này dừng ngay · phòng ~12s" : "Máy này dừng ngay"}>
            {roomWide ? "Dừng AI cả phòng" : "Dừng AI máy này"}
          </button>
          <small>{roomWide ? "Máy này dừng ngay · phòng ~12s" : "Máy này dừng ngay"}</small>
        </div>
      )}
      {!!halted && (
        <div className="ai-halted" role="status">
          <span className="tm-grow"><b>AI phòng đang tạm dừng</b>{haltedBy ? ` · ${haltedBy} đã bấm` : ""}</span>
          {!room.joinedId && <button type="button" className="btn tm-outline" disabled={busy} onClick={resume}>Bỏ dừng</button>}
        </div>
      )}
      {(error || policy.error) && <p role="alert" className="tm-error ai-full">{error || policy.error}</p>}
    </div>
  );
}
