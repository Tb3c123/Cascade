import { CrewCircleSvg } from "./CrewCircleSvg";
import { CrewLogBox } from "./CrewLogBox";
import { CrewMerge } from "./CrewMerge";
import { CrewPlanCard } from "./CrewPlanCard";
import { CrewUsageBar } from "./CrewUsageBar";
import { useCrew } from "./useCrew";
import "./crew.css";
import "./crewPanel.css";

const ENDED = { done: "Phiên đã hoàn tất", cancelled: "Đã hạ về Orchestrator" };

export function CrewPane({ threadId, running }: { threadId?: string | null; running: boolean }) {
  const { crew, error, busy, act, reload } = useCrew(threadId, running);
  const status = crew?.session.status;

  return (
    <div className="rp-scroll cw-pane">
      {error && (
        <div className="cw-error" role="alert">
          <span>{error}</span>
          <button type="button" className="btn sm ghost" onClick={() => void reload()}>Thử lại</button>
        </div>
      )}
      {crew === undefined && !error && <p className="ov-empty">Đang tải Bàn tròn…</p>}
      {crew === null && (
        <div className="cw-empty">
          <b>Chưa có phiên Bàn tròn</b>
          <p>Chế độ Đơn và Orchestrator không tốn thêm token cho Bàn tròn.</p>
          <p>Khi gặp việc lớn, Lead sẽ lập kế hoạch Bàn tròn để anh duyệt trước khi chạy.</p>
        </div>
      )}
      {crew && (
        <>
          {(status === "done" || status === "cancelled") && <span className="cw-tag">{ENDED[status]} · {crew.session.title}</span>}
          <CrewPlanCard crew={crew} busy={busy} onAction={(a) => void act(a)} />
          {threadId && <CrewMerge key={`m-${crew.session.id}`} threadId={threadId} crew={crew} running={running} />}
          <CrewUsageBar crew={crew} />
          <CrewCircleSvg crew={crew} />
          <CrewLogBox key={crew.session.id} crew={crew} />
        </>
      )}
    </div>
  );
}
