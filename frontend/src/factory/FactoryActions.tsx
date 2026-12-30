import { DispatchGate } from "./DispatchGate";
import { fx } from "./text";
import type { FactoryAction, FactorySnapshot } from "./types";
import type { useDispatch } from "./useDispatch";
import type { useFactoryAction } from "./useFactoryAction";

type Choice = [FactoryAction, string, string];
const GATES: Record<string, Choice[]> = {
  plan_approval: [["approve", fx.approve, "fx-primary"], ["abort", fx.cancel, ""]],
  round_limit: [["extend", fx.extend, "fx-primary"], ["accept", fx.accept, ""], ["abort", fx.abort, "fx-danger"]],
  pre_commit: [["deliver", fx.deliver, "fx-primary"], ["abort", fx.cancel, ""]],
};

interface Props { factory: FactorySnapshot; actions: ReturnType<typeof useFactoryAction>; busy: boolean; dispatch?: ReturnType<typeof useDispatch> }

/** Cổng cần người quyết: luôn hiện, kể cả khi Dock đang thu gọn. */
export function FactoryActions({ factory, actions, busy, dispatch }: Props) {
  const { gate, max_rounds, status } = factory;
  const delivering = !!factory.deliver_approved_at && status === "active";
  const choices = gate && !delivering ? GATES[gate] : undefined;
  const resume = status === "active" && (actions.needsResume || (delivering && !busy));
  if (!choices && !resume && !delivering && !actions.error) return null;
  const note = delivering ? (resume ? fx.deliverIdle : fx.delivering)
    : gate === "plan_approval" ? fx.approveNote : gate === "round_limit" ? fx.limitNote(max_rounds)
    : gate === "pre_commit" ? fx.commitNote : resume ? fx.resumeNote : "";
  if (dispatch && gate === "plan_approval") return <DispatchGate actions={actions} dispatch={dispatch} />;
  return (
    <div className="fx-gate" data-gate={delivering ? "deliver" : gate ?? "resume"}>
      {note && <p role="status">{note}</p>}
      <div className="fx-gate-buttons">
        {choices?.map(([action, label, tone]) => (
          <button key={action} type="button" className={`fx-btn ${tone}`} disabled={actions.pending !== null}
            aria-busy={actions.pending === action} onClick={() => void actions.act(action)}>{label}</button>
        ))}
        {!choices && resume && (
          <button type="button" className="fx-btn fx-primary" disabled={busy || actions.pending !== null}
            onClick={() => void actions.resume()}>{fx.resume}</button>
        )}
      </div>
      {actions.error && <p className="fx-error" role="alert">{actions.error}</p>}
    </div>
  );
}
