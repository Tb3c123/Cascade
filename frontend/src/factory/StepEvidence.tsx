import { useState } from "react";
import { getStepEvidence } from "./api";
import { fx } from "./text";
import type { FactoryStep, StepEvidence } from "./types";

const MAX_CHARS = 4000;
const show = (value: unknown) => (typeof value === "string" ? value : JSON.stringify(value, null, 2) ?? "").slice(0, MAX_CHARS);

/** Chứng cứ chỉ tải khi người dùng bấm xem. */
export function StepEvidenceBlock({ threadId, step }: { threadId: string; step: FactoryStep }) {
  const [state, setState] = useState<"idle" | "loading" | "failed" | StepEvidence>("idle");
  const load = () => {
    setState("loading");
    void getStepEvidence(threadId, step.id).then(setState).catch(() => setState("failed"));
  };
  if (typeof state === "string") {
    return (
      <div className="fx-evidence-ask">
        {state === "failed" && <span className="fx-error" role="alert">{fx.evidenceFailed}</span>}
        <button type="button" className="fx-btn" disabled={state === "loading"} onClick={load}>
          {state === "loading" ? fx.evidenceLoading : state === "failed" ? fx.retry : fx.evidence}
        </button>
      </div>
    );
  }
  return (
    <div className="fx-evidence">
      <span className="fx-tag">{state.self_reported ? fx.selfReported : fx.evidenceTag}</span>
      {state.summary && <p>{state.summary}</p>}
      {state.evidence != null && <pre>{show(state.evidence)}</pre>}
    </div>
  );
}
