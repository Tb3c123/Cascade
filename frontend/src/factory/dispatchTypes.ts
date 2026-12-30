import type { ThreadRow } from "../api/types";
import type { FactorySnapshot } from "./types";

export type FactoryBadgeStatus = FactorySnapshot["status"];

/** Trạng thái gọn của một dây chuyền, không tốn token. */
export interface ThreadFactoryBadge {
  status: FactoryBadgeStatus; gate?: string | null;
  round: number; max_rounds: number; running_count: number;
}

export interface FactoryDispatchCard extends ThreadFactoryBadge {
  session_id: string; target_thread_id: string; title: string;
  goal?: string; created_at: number; updated_at: number;
}

export interface DispatchBody { session_id?: string; worktree?: boolean; brief?: string }
export interface DispatchResp { thread: ThreadRow; factory: FactorySnapshot; created: boolean }

/** `created` = Thread Factory vừa tạo, cần gửi tin khởi chạy Lead. */
export type OnDispatched = (thread: ThreadRow, created: boolean) => void;
