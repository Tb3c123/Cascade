import type { FactorySnapshot, FactoryStage, FactoryStep, FactoryStepStatus } from "./types";

export const STAGES: FactoryStage[] = ["plan", "dev", "qc", "deliver"];
export type EdgeState = "idle" | "flow" | "done";
export interface RoundInfo { round: number; defects: number; state: "running" | "defects" | "passed" | "stopped" | "pending"; stage?: FactoryStage }

/** `rev` đơn điệu trong một phiên: ảnh chụp cũ hơn (phát lại, poll trễ) bị bỏ qua. */
export function mergeSnapshot(prev: FactorySnapshot | null, next: FactorySnapshot): FactorySnapshot {
  return prev && prev.session_id === next.session_id && next.rev < prev.rev ? prev : next;
}

export const isFinished = (f: FactorySnapshot) => f.status === "done" || f.status === "cancelled";

/** Kế hoạch và Bàn giao chỉ có một lần; Dev và QC tách theo vòng. */
export function stageSteps(f: FactorySnapshot, stage: FactoryStage, round: number): FactoryStep[] {
  const looped = stage === "dev" || stage === "qc";
  return f.steps.filter((s) => s.stage === stage && (!looped || s.round_no === round)).sort((a, b) => a.seq - b.seq);
}

export const roundDefects = (f: FactorySnapshot, round: number) =>
  stageSteps(f, "qc", round).reduce((sum, s) => sum + s.defects, 0);

export const totalDefects = (f: FactorySnapshot) =>
  f.steps.reduce((sum, s) => sum + (s.stage === "qc" ? s.defects : 0), 0);

/** Lỗi của lần QC đã chấm gần nhất: còn mở cho tới khi QC kiểm lại. */
export function openDefects(f: FactorySnapshot): number {
  const judged = f.steps.filter((s) => s.stage === "qc" && (s.status === "done" || s.status === "failed"));
  return judged.length ? roundDefects(f, Math.max(...judged.map((s) => s.round_no))) : 0;
}

export const activeWorkers = (f: FactorySnapshot) =>
  new Set(f.steps.filter((s) => s.status === "running").map((s) => s.worker_id ?? s.id)).size;

export function rounds(f: FactorySnapshot): RoundInfo[] {
  const numbers = new Set(f.steps.filter((s) => s.stage === "dev" || s.stage === "qc").map((s) => s.round_no));
  if (f.round > 0) numbers.add(f.round);
  return [...numbers].sort((a, b) => a - b).map((round) => {
    const steps = [...stageSteps(f, "dev", round), ...stageSteps(f, "qc", round)];
    const running = steps.find((s) => s.status === "running");
    const defects = roundDefects(f, round);
    const qc = stageSteps(f, "qc", round);
    const state = running ? "running" : defects > 0 ? "defects"
      : steps.some((s) => s.status === "interrupted" || s.status === "cancelled" || s.status === "failed") ? "stopped"
      : qc.length && qc.every((s) => s.status === "done") ? "passed" : "pending";
    return { round, defects, state, stage: running?.stage };
  });
}

export function stageStatus(f: FactorySnapshot, stage: FactoryStage, round: number): FactoryStepStatus {
  const steps = stageSteps(f, stage, round);
  // Máy chủ có thể không ghi bước Kế hoạch: đã có Dev nghĩa là kế hoạch xong.
  if (!steps.length) return stage === "plan" && f.steps.some((s) => s.stage === "dev") ? "done" : "pending";
  const has = (status: FactoryStepStatus) => steps.some((s) => s.status === status);
  if (has("running")) return "running";
  if (has("failed") || (stage === "qc" && roundDefects(f, round) > 0)) return "failed";
  if (has("interrupted")) return "interrupted";
  if (has("cancelled")) return "cancelled";
  return steps.every((s) => s.status === "done") ? "done" : "pending";
}

export function stageSummary(f: FactorySnapshot, round: number) {
  return STAGES.map((stage) => {
    const running = stageSteps(f, stage, round).find((s) => s.status === "running");
    return { stage, status: stageStatus(f, stage, round), since: running?.started_at ?? null };
  });
}

/** Ba đường nối giữa bốn trạm: chỉ nhánh dẫn vào trạm đang chạy mới chuyển động. */
export function edgeStates(statuses: FactoryStepStatus[]): EdgeState[] {
  return statuses.slice(1).map((to, i) =>
    to === "running" ? "flow" : statuses[i] !== "pending" && statuses[i] !== "running" && to !== "pending" ? "done" : "idle");
}

/** Trạm nên mở sẵn: trạm đang chạy, không có thì trạm vừa có bước mới nhất. */
export function autoStage(f: FactorySnapshot, round: number): FactoryStage | null {
  const steps = STAGES.flatMap((stage) => stageSteps(f, stage, round)).sort((a, b) => a.seq - b.seq);
  return (steps.filter((s) => s.status === "running").at(-1) ?? steps.at(-1))?.stage ?? null;
}

export const elapsed = (f: FactorySnapshot, now: number) =>
  Math.max(0, Math.floor((isFinished(f) ? f.updated_at : now) - f.started_at));
