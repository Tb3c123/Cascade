// Ràng buộc Auto-claim: chỉ Plan/Edit, trần lượt 1..100 trong 24h.
import type { AgentLocal } from "../../api/roomIssues";
import type { ExecutionMode } from "../../api/types";

export const DEFAULT_DAILY_LIMIT = 20;

export const modeLocked = (mode: ExecutionMode, autoClaim: boolean) => autoClaim && mode !== "plan" && mode !== "edit";

export const clampDailyLimit = (n: number) =>
  Number.isFinite(n) && n !== 0 ? Math.min(100, Math.max(1, Math.round(n))) : DEFAULT_DAILY_LIMIT;

/** Cấu hình hợp lệ để gửi lên máy chủ; bản cũ chưa có hai trường này thì điền mặc định. */
export function applyAutoClaim(local: AgentLocal): AgentLocal {
  const auto_claim = !!local.auto_claim;
  return {
    ...local,
    auto_claim,
    daily_limit: clampDailyLimit(local.daily_limit),
    execution_mode: modeLocked(local.execution_mode, auto_claim) ? "edit" : local.execution_mode,
  };
}
