// Kiểu dữ liệu khớp 1-1 với backend/src/api/* (.state/runs/phase3_contract.md); gom trường/dòng có chủ đích (<= 150 dòng).
export type CliName = "agy" | "claude" | "codex";
export type CliPref = "auto" | CliName;
export type ExecutionMode = "plan" | "edit" | "auto" | "turbo";
export type EffortLevel = "low" | "medium" | "high" | "xhigh" | "max";
export type TierName = "light" | "balanced" | "deep" | "orchestrator";
export type AuthStage = "totp" | "active";
// biome-ignore format: compact
export interface HealthInfo { ok: boolean; db: string; bwrap_ready: boolean; workspace_root: string }
// biome-ignore format: compact
export interface AuthMe { setup_required: boolean; stage: AuthStage | null; csrf_token: string | null; passkey_count?: number; recovery_codes_left?: number; linked_providers?: string[]; oauth_configured?: { github: boolean; google: boolean } }
// biome-ignore format: compact
export interface AuthStageResp { stage: AuthStage; csrf_token: string; otpauth_uri?: string }
// biome-ignore format: compact
export interface WorkspaceInfo {
  id: string; name: string; dir: string; kind: "root" | "system" | "homenas_ops" | "standalone_dev" | "linked";
  has_agents_md: boolean; kanboard_project_id: number | null;
}
// biome-ignore format: compact
// biome-ignore format: compact
export interface ModelItem { id: string; label: string; pool: string; heavy: boolean; efforts: EffortLevel[] }
// biome-ignore format: compact
export interface ModelCatalog { fetched_at: number; agy: ModelItem[]; claude: ModelItem[]; codex: ModelItem[] }
// biome-ignore format: compact
export interface NativeSessionItem { cli: CliName; native_id: string; title: string; modified_at: number; status: string; workspace_id?: string | null }
// biome-ignore format: compact
export interface TierTarget { model: string; effort: EffortLevel }
// biome-ignore format: compact
export interface RoleRoute { cli: CliName; tier: TierName }
// biome-ignore format: compact
export interface ContextGuardConfig { warn_turns: number; rollover_turns: number; remind_pct: number; manual_remind: boolean; remind_tokens: { claude: number; codex: number; agy: number }; rotate_tokens?: import("../context/types").RotateTokens }
// biome-ignore format: compact
export interface TaskRoute { tier: TierName; cli_order: CliName[] }
// biome-ignore format: compact
export interface OrchestratorSettings {
  rotation_order: CliName[]; use_agy_3p_pool: boolean; gemini_low_threshold_pct: number;
  auto_max_effort: EffortLevel; background_tier: TierName;
  tier_map: Record<string, Record<string, TierTarget>>;
  role_routes: Record<string, RoleRoute>; context_guard: ContextGuardConfig;
  quota_rotate_pct: number; task_routes: Record<string, TaskRoute>;
}
// biome-ignore format: compact
export interface CliQuotaView {
  cli: CliName; source: string; observed_at: number | null; stale: boolean; cooldown_until: number | null;
  h5_used_pct: number | null; h5_reset_at: string | null; week_used_pct: number | null; week_reset_at: string | null;
  agy_3p_h5_used_pct: number | null; agy_3p_week_used_pct: number | null;
  agy_3p_h5_reset_at: string | null; agy_3p_week_reset_at: string | null;
  cost_day_usd: number | null; cost_week_usd: number | null; tokens_5h: number | null; plan_type: string | null;
}

// biome-ignore format: compact
export interface ThreadRow {
  id: string; title: string; workspace_id: string | null; workspace_path: string | null;
  execution_mode: ExecutionMode; agent_role: string; skills: string[];
  preferred_cli: CliPref; preferred_tier: TierName; preferred_model?: string; preferred_effort?: EffortLevel;
  created_at: number; updated_at: number; parent_thread_id: string | null; checkpoint_summary: string | null;
  has_active_run?: boolean; worktree_branch?: string | null; worktree_state?: import("../topbar/worktreeModel").WorktreeState | null; kanboard_task_id?: number | null; kanboard_project_id?: number | null; kind?: "personal" | "schedule" | "team_ping" | "team_issue"; archived_at?: number | null; pinned_at?: number | null; is_remote_run?: boolean; run_info?: import("../shared/observability").RunInfo; workflow?: "chat" | "factory"; factory_badge?: import("../factory/dispatchTypes").ThreadFactoryBadge | null;
}
// biome-ignore format: compact
export interface ThreadSegment { id: number; start_seq: number; end_seq: number | null; started_at: number; ended_at: number | null; cli?: CliName | null; reason?: string | null; title?: string | null; meta_json?: string | null }
// biome-ignore format: compact
export interface CliSessionRow {
  thread_id: string; cli: CliName; native_id: string; created_by_app: boolean;
  last_message_seq: number | null; turn_count: number; est_bytes: number; updated_at: number; ctx_tokens: number | null;
  guard: "none" | "warn" | "rollover_due"; over_tokens: boolean; remind_limit?: number; compact_supported?: boolean; compact_reason?: string | null;
}
// biome-ignore format: compact
export interface ThreadDetail {
  thread: ThreadRow; native_sessions: CliSessionRow[]; has_active_run: boolean; active_run_id: string | null;
}
// biome-ignore format: compact
export interface MessageRow {
  id: string; thread_id: string; seq: number; run_id: string; role: "user" | "assistant" | "system";
  cli: CliName | null; content: string; status: string; created_at: number;
  attachments?: { id: string; filename: string; media_type: string }[];
}
// biome-ignore format: compact
export interface AttachmentRow {
  id: string; thread_id: string; message_seq: number | null; storage_key: string;
  filename: string; media_type: string; size_bytes: number; created_at: number;
}
// biome-ignore format: compact
export interface SendMessageReq {
  content: string; cli?: CliPref; model?: string; effort?: EffortLevel; tier?: TierName;
  auto_failover?: boolean; attachment_ids?: string[];
}
// biome-ignore format: compact
export interface SendMessageResp { run_id: string; message_id: string; cli: CliName; model: string; effort: EffortLevel; user_seq: number; assistant_seq: number }

// biome-ignore format: compact
export interface ToolLogEntry { tool_id: string; name: string; phase: string; summary: string; at?: number; started_at?: number; ended_at?: number }
// biome-ignore format: compact
export interface SwitchBannerInfo { from: CliName; to: CliName; reason: string }

// biome-ignore format: compact
export interface SseTokenEvent { message_id: string; text: string }
// biome-ignore format: compact
export interface SseHandoffEvent { from_cli: CliName | null; to_cli: CliName; kind: string; reason?: string }
// biome-ignore format: compact
export interface SseFailoverEvent { from_cli: CliName; from_model: string; reason: string; cooldown_until: number | null }
// biome-ignore format: compact
export interface SseUsageEvent { cli: CliName; input_tokens: number; output_tokens: number; cost_micro_usd: number }
// biome-ignore format: compact
export interface SseDoneEvent {
  message_id: string; cli: CliName; model: string; status: string; context_guard: string | null;
}
// biome-ignore format: compact
export interface SseErrorEvent { message_id: string; code: string; message: string; retryable: boolean }
// biome-ignore format: compact
export type WorkerRunEntry = import("../shared/observability").WorkerTiming & { worker_id: string; cli: CliName; role: string; status: "running" | "done" | "error" | "cancelled"; thinking: string; text: string; prompt?: string; model?: string };
// biome-ignore format: compact
export type SseWorkerEvent = import("../shared/observability").WorkerTiming & { message_id: string; worker_id: string; cli: CliName; role: string; model?: string; phase: "started" | "thinking" | "token" | "done" | "error" | "cancelled"; text?: string };
// biome-ignore format: compact
export interface SlashItem { name: string; kind: "skill" | "command"; source: string; group: string; description: string; path?: string | null }
// biome-ignore format: compact
export interface KanboardColumn { id: number; title: string; position: number }
// biome-ignore format: compact
export interface KanboardTask { id: number; title: string; description: string; column_id: number; color_id?: string; score?: number; is_active?: number; date_modification?: number }
// biome-ignore format: compact
export interface KanboardComment { id: number; username?: string; comment: string; date_creation: number }
// biome-ignore format: compact
export interface LinkedKanboardThread { id: string; title: string; preferred_cli: string; updated_at: number; has_active_run: boolean }
export interface FactorySummary { session_id: string; title: string; status: "proposed" | "active" | "waiting_po" | "done" | "cancelled"; gate?: string | null; round: number; max_rounds: number; running_count: number }
// biome-ignore format: compact
export interface KanboardBoardResp { configured: boolean; project_id: number; columns: KanboardColumn[]; tasks: KanboardTask[]; linked_threads?: Record<string, LinkedKanboardThread[]>; factory_summaries?: Record<string, FactorySummary>; error?: string | null }
// biome-ignore format: compact
export interface FileReadResp { path: string; name: string; kind: "markdown" | "html" | "code" | "image"; lang: string; content: string; total_lines: number; truncated: boolean; age_secs: number }
// biome-ignore format: compact
export interface QuestionOption { label: string; description?: string | null }
// biome-ignore format: compact
export interface QuestionItem { question: string; header?: string | null; options: QuestionOption[]; multi_select: boolean }
// biome-ignore format: compact
export interface QuestionPrompt { id: string; questions: QuestionItem[] }
// biome-ignore format: compact
export interface SseQuestionEvent { message_id: string; cli: CliName; question: QuestionPrompt }

// biome-ignore format: compact
export interface SseHandlers {
  onToken?: (e: SseTokenEvent) => void;
  onThinking?: (e: SseTokenEvent) => void;
  onTool?: (e: ToolLogEntry) => void;
  onWorker?: (e: SseWorkerEvent) => void;
  onQuestion?: (e: SseQuestionEvent) => void;
  onHandoff?: (e: SseHandoffEvent) => void;
  onFailover?: (e: SseFailoverEvent) => void;
  onUsage?: (e: SseUsageEvent) => void;
  onDone?: (e: SseDoneEvent) => void;
  onError?: (e: SseErrorEvent) => void;
  onConnectionError?: () => void;
}
