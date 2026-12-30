import { useRef } from "react";
import type { MessageRow, WorkerRunEntry } from "../api/types";
import type { SkillMap } from "../shared/messageSkills";
import { collectWorkers, sameWorkers, type StationWorkers } from "./workers";

/** Giữ nguyên đối tượng khi worker không đổi, để Dock không vẽ lại theo từng token của Lead. */
export function useStationWorkers(messages: MessageRow[], live: Record<string, WorkerRunEntry[]> | undefined, skills: SkillMap, streamingId?: string | null) {
  const last = useRef<StationWorkers>({});
  const next = collectWorkers(messages, live, skills, streamingId);
  if (!sameWorkers(last.current, next)) last.current = next;
  return last.current;
}
