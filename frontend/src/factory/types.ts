export type FactoryStage = "plan" | "dev" | "qc" | "deliver";
export type FactoryStepStatus = "pending" | "running" | "done" | "failed" | "interrupted" | "cancelled";
type FactoryStatus = "proposed" | "active" | "waiting_po" | "done" | "cancelled";
type FactoryGate = "plan_approval" | "round_limit" | "pre_commit" | null;
export type FactoryAction = "approve" | "extend" | "accept" | "abort" | "deliver";

export interface FactoryStep {
  id: string; seq: number; round_no: number; stage: FactoryStage;
  role: string; cli: string; permission: string;
  worker_id: string | null; message_id: string | null;
  status: FactoryStepStatus; defects: number; summary: string;
  has_evidence: boolean; started_at: number; ended_at: number | null;
}

export interface FactoryMilestone {
  id: string; title: string; stage: FactoryStage; acceptance: string;
  status: "pending" | "in_progress" | "done";
  summary?: string; completed_at?: number | null;
}

export interface FactoryPlan {
  goal: string; plan_path?: string | null; locked_at?: number | null; milestones: FactoryMilestone[];
}

export interface FactorySnapshot {
  session_id: string; thread_id: string; title: string; mode: string;
  rev: number; status: FactoryStatus; round: number; max_rounds: number;
  gate: FactoryGate; stop_reason: string | null;
  started_at: number; updated_at: number; steps: FactoryStep[];
  plan?: FactoryPlan | null; deliver_approved_at?: number | null;
  source_thread_id?: string | null; plan_snapshot_path?: string | null;
}

export interface StepEvidence {
  step_id: string; self_reported: boolean; summary: string; evidence: unknown;
}

/** Bước công cụ đang chạy của một worker, lấy từ luồng `worker`. */
export type LiveSteps = Record<string, { step?: string | null; step_started_at?: number | null }>;
