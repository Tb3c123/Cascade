import type { MessageRow, WorkerRunEntry } from "../api/types";
import { skillsFor, type SkillMap } from "../shared/messageSkills";
import type { MessageSkill } from "../shared/observability";
import { extractWorkers, normalizeSettledWorkers } from "../chat/workerRuns";
import { isFinished } from "./model";
import type { FactorySnapshot } from "./types";

export interface StationWorker { worker: WorkerRunEntry; skills: MessageSkill[]; at: number }
export type StationWorkers = Record<string, StationWorker>;

/** Worker thuộc phiên: trùng một bước, hoặc phiên chưa xong và worker chạy sau khi phiên mở. */
export function inFactory(f: FactorySnapshot | null, w: Pick<WorkerRunEntry, "worker_id" | "started_at">, messageAt: number) {
  if (!f) return false;
  if (f.steps.some((s) => s.worker_id === w.worker_id)) return true;
  return !isFinished(f) && (w.started_at ?? messageAt) >= f.started_at;
}

// Tin đã lưu không đổi nội dung: chỉ đọc thẻ worker một lần cho mỗi đối tượng tin.
const saved = new WeakMap<MessageRow, WorkerRunEntry[]>();
function savedWorkers(msg: MessageRow) {
  let list = saved.get(msg);
  if (!list) saved.set(msg, list = extractWorkers(msg.content).workers);
  return list;
}

/** Gom worker của mọi tin đang tải (luồng sống ưu tiên hơn bản đã lưu) cho ngăn Soi trạm. */
export function collectWorkers(messages: MessageRow[], live: Record<string, WorkerRunEntry[]> = {}, skills: SkillMap = {}, streamingId?: string | null) {
  const out: StationWorkers = {};
  for (const msg of messages) {
    if (msg.role !== "assistant") continue;
    const list = live[msg.id]?.length ? live[msg.id] : savedWorkers(msg);
    for (const worker of normalizeSettledWorkers(list, msg.status, msg.id === streamingId)) {
      out[worker.worker_id] = { worker, skills: skillsFor(skills[msg.id], worker.worker_id), at: msg.created_at };
    }
  }
  return out;
}

const shallow = (a: object, b: object) => {
  const keys = Object.keys(a);
  return keys.length === Object.keys(b).length && keys.every((k) => a[k as keyof typeof a] === b[k as keyof typeof b]);
};

export const sameWorkers = (a: StationWorkers, b: StationWorkers) =>
  Object.keys(a).length === Object.keys(b).length
  && Object.entries(a).every(([id, x]) => !!b[id] && shallow(x.worker, b[id].worker) && shallow(x.skills, b[id].skills));
