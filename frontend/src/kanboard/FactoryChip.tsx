import type { FactorySummary } from "../api/types";
import { kb } from "./text";

export function factoryLabel(f: FactorySummary) {
  if (f.status !== "active") return kb.factoryStatus[f.status];
  return kb.factoryRound(f.round, f.max_rounds, f.running_count > 0);
}

export function FactoryChip({ factory }: { factory: FactorySummary }) {
  return <span className={`kbv-chip kbv-factory ${factory.status}`} title={factory.title}>{factoryLabel(factory)}</span>;
}
