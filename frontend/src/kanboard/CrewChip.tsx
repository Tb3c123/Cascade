import type { CrewSummary } from "./filters";
import { kb } from "./text";

function label(crew: CrewSummary) {
  if (crew.status === "proposed") return kb.crewProposed;
  if (crew.status === "done") return kb.crewDone;
  if (crew.status === "cancelled") return kb.crewCancelled;
  return crew.working_count > 0 ? kb.crewWorking(crew.working_count) : kb.crewActive(crew.member_count);
}

export function CrewChip({ crew }: { crew: CrewSummary }) {
  return <span className={`kbv-chip kbv-crew ${crew.status}`} title={crew.title}>{label(crew)}</span>;
}
