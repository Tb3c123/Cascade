import type { EffortLevel, OrchestratorSettings, TierName } from "../api";
import { vi } from "../shared/vi";

/** Kiểu và hằng số dùng chung của các trình sửa cài đặt (tách riêng để tránh import vòng). */
export interface EditorProps {
  draft: OrchestratorSettings;
  onChange: (next: OrchestratorSettings) => void;
}

export const TIERS: TierName[] = ["light", "balanced", "deep", "orchestrator"];
export const EFFORTS: { id: EffortLevel; label: string }[] = [
  { id: "low", label: vi.composer.effortLow },
  { id: "medium", label: vi.composer.effortMedium },
  { id: "high", label: vi.composer.effortHigh },
];
