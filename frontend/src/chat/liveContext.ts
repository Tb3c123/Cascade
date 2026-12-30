import { createContext } from "react";
import type { SkillMap } from "../shared/messageSkills";
import type { RunInfo } from "../shared/observability";

export interface LiveValue {
  threadId: string | null;
  runInfo: RunInfo | null;
  skillsByMsg: SkillMap;
}
/** Dữ liệu trực tiếp của chat đang mở, để khỏi truyền qua từng tầng danh sách tin. */
export const LiveContext = createContext<LiveValue>({ threadId: null, runInfo: null, skillsByMsg: {} });
