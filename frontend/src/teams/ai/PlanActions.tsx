import { useEffect, useState } from "react";
import { ApiError } from "../../api/client";
import type { RoomMessage } from "../../api/rooms";
import { useAction } from "../useAction";
import { type PlanRef, continuePlan, discardPlan, listLocalPlans } from "./api";
import { resolvePlanRef } from "./model";

interface Props { message: RoomMessage; onOpenThread: (id: string) => void }

/** Kế hoạch máy này tự lập khi vắng: xem, duyệt chạy tiếp (kèm `plan_hash`) hoặc bỏ. */
export function PlanActions({ message, onOpenThread }: Props) {
  const [plans, setPlans] = useState<PlanRef[]>([]);
  const [handled, setHandled] = useState("");
  const [threadId, setThreadId] = useState("");
  const [round, setRound] = useState(0);
  const { busy, error, run } = useAction();
  // biome-ignore lint/correctness/useExhaustiveDependencies: `round` và trạng thái ping buộc tải lại sau khi mã kế hoạch đổi.
  useEffect(() => {
    let alive = true;
    listLocalPlans().then(({ items }) => { if (alive) setPlans(items); }).catch(() => {});
    return () => { alive = false; };
  }, [message.id, message.ping_status, message.hold, round]);
  const { planThread, hash } = resolvePlanRef(plans, message);
  const approve = () => void run(async () => {
    try {
      const res = await continuePlan(message.id, hash, "edit");
      setThreadId(res?.thread_id ?? "");
      setHandled("Đã duyệt, đang chạy tiếp.");
    } catch (e) {
      if (!(e instanceof ApiError) || e.status !== 409) throw e;
      setRound((n) => n + 1);
      throw new ApiError(409, e.code, e.message || "Kế hoạch hoặc mã nguồn đã đổi. Hãy xem lại kế hoạch.");
    }
  });
  const discard = () => {
    if (!window.confirm("Bỏ kế hoạch này?")) return;
    void run(async () => { await discardPlan(message.id); setHandled("Đã bỏ kế hoạch."); });
  };

  if (handled) {
    return (
      <div className="ai-plan" role="status">
        <span>{handled}</span>
        {threadId && <button type="button" className="btn tm-outline" onClick={() => onOpenThread(threadId)}>Mở phiên chạy</button>}
      </div>
    );
  }
  return (
    <section className="ai-plan" aria-label="Kế hoạch chờ duyệt">
      <div className="ai-planhead">
        <span className="ai-badge">Kế hoạch chờ duyệt</span>
        <small>Chỉ lưu trên máy này · Claude chỉ đọc</small>
      </div>
      <div className="ai-planacts">
        <button type="button" className="btn primary" disabled={!planThread} onClick={() => onOpenThread(planThread)}>Xem kế hoạch</button>
        <button type="button" className="btn ai-approve" disabled={busy || !hash} onClick={approve}>Duyệt & chạy tiếp</button>
        <button type="button" className="btn tm-outline" disabled={busy} onClick={discard}>Bỏ</button>
      </div>
      {error && <p role="alert" className="tm-error">{error}</p>}
    </section>
  );
}
