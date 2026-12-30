import { fx } from "./text";
import type { useDispatch } from "./useDispatch";
import type { useFactoryAction } from "./useFactoryAction";
import "./factoryDispatch.css";

interface Props { actions: ReturnType<typeof useFactoryAction>; dispatch: ReturnType<typeof useDispatch> }

/** Cổng duyệt kế hoạch ở phòng Trao đổi: chuyển sang Factory thay vì chạy tại chỗ. */
export function DispatchGate({ actions, dispatch }: Props) {
  const locked = actions.pending !== null || dispatch.pending;
  const error = dispatch.error || actions.error;
  return (
    <div className="fx-gate" data-gate="plan_approval">
      <p role="status">{fx.dispatchNote}</p>
      <label className="fx-worktree">
        <input type="checkbox" checked={dispatch.worktree} disabled={locked} onChange={(e) => dispatch.setWorktree(e.target.checked)} />
        {fx.worktree}
      </label>
      <div className="fx-gate-buttons">
        <button type="button" className="fx-btn fx-primary" disabled={locked} aria-busy={dispatch.pending}
          onClick={() => void dispatch.run()}>{fx.dispatch}</button>
        <button type="button" className="fx-btn" disabled={locked} aria-busy={actions.pending === "abort"}
          onClick={() => void actions.act("abort")}>{fx.cancel}</button>
      </div>
      {error && <p className="fx-error" role="alert">{error}{dispatch.treeBusy && ` ${fx.treeBusyHint}`}</p>}
    </div>
  );
}
