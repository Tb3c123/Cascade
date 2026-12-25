import { CrewCircleSvg } from "./CrewCircleSvg";
import { CrewLogBox } from "./CrewLogBox";
import { CrewMerge } from "./CrewMerge";
import { CrewPlanCard } from "./CrewPlanCard";
import { CrewUsageBar } from "./CrewUsageBar";
import { useCrew } from "./useCrew";
import "./crew.css";
import "./crewPanel.css";

export function CrewPane({ threadId, running }: { threadId?: string | null; running: boolean }) {
  const { crew, error, busy, act, reload } = useCrew(threadId, running);
  const status = crew?.session.status;
  const ended = status === "done" || status === "cancelled";
  const details = crew && (
    <>
      {threadId && <CrewMerge key={`m-${crew.session.id}`} threadId={threadId} crew={crew} running={running} />}
      <CrewUsageBar crew={crew} />
      <CrewCircleSvg crew={crew} />
      <CrewLogBox key={crew.session.id} crew={crew} />
    </>
  );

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
      {crew && ended && (
        <>
          <div className="cw-empty">
            <b>Chưa có phiên Bàn tròn đang chạy</b>
            <p>Khi có việc lớn nhiều mảng, Lead sẽ đề xuất Bàn tròn tại đây.</p>
          </div>
          <details key={crew.session.id} className="cw-history">
            <summary>{status === "done" ? "Phiên gần nhất đã xong" : "Đề xuất gần nhất đã đóng"} · {crew.session.title} (bấm xem lại)</summary>
            <div className="cw-historybody">{details}</div>
          </details>
        </>
      )}
      {crew && !ended && (
        <>
          <CrewPlanCard crew={crew} busy={busy} onAction={(a) => void act(a)} />
          {details}
        </>
      )}
    </div>
  );
}
