import { useContext, useEffect, useRef, useState } from "react";
import { ApiError } from "../api/client";
import { errorText } from "../api/rooms";
import { type CloneRequest, cancelRoomClone, getRoomClone, startRoomClone } from "./cloneApi";
import { type CloneJob, existingRepo, isRunning } from "./cloneModel";
import { ProjectActionsContext } from "./projectActions";

interface State { url: string; job?: CloneJob; conflict?: { dir: string; message: string }; error?: string }

// Giữ lượt clone khi đổi tab hay đóng modal; tải lại trang thì mất.
const store = new Map<string, State>();
export const cloneKey = (hostUrl: string, roomId: string, projectId = "") => `${hostUrl}|${roomId}|${projectId}`;
/** Gọi khi người dùng tự đổi thư mục gắn: bỏ kết quả clone cũ. */
export const forgetClone = (key: string) => { store.delete(key); };

export function useClone(req: Omit<CloneRequest, "use_login" | "link_existing">) {
  const key = cloneKey(req.host_url, req.room_id, req.project_id);
  const [, setVersion] = useState(0);
  const [busy, setBusy] = useState(false);
  const context = useContext(ProjectActionsContext);
  const actions = useRef(context);
  actions.current = context;
  const saved = store.get(key);
  const state: State = saved?.url === req.url ? saved : { url: req.url };
  const update = (next: Omit<State, "url">) => { store.set(key, { url: req.url, ...next }); setVersion((v) => v + 1); };
  const latest = useRef(update);
  latest.current = update;
  const job = state.job;
  const [tick, setTick] = useState(0);

  // biome-ignore lint/correctness/useExhaustiveDependencies: `tick` hẹn lượt hỏi kế tiếp.
  useEffect(() => {
    if (!job || !isRunning(job)) return;
    let alive = true;
    const timer = setTimeout(() => {
      getRoomClone(job.job_id).then((next) => {
        if (!alive) return;
        latest.current({ job: next });
        if (next.status === "done") actions.current.linked();
        setTick((t) => t + 1);
      }).catch((e) => {
        if (!alive) return;
        if (e instanceof ApiError && e.status === 404) latest.current({ error: "Không còn theo dõi được lượt clone (máy chủ có thể đã khởi động lại)." });
        else setTick((t) => t + 1);
      });
    }, 1500);
    return () => { alive = false; clearTimeout(timer); };
  }, [job?.job_id, job?.status, tick]);

  const start = async (useLogin: boolean, linkExisting = false) => {
    if (busy) return;
    setBusy(true);
    try {
      const { job_id } = await startRoomClone({ ...req, use_login: useLogin, link_existing: linkExisting });
      update({ job: { job_id, status: linkExisting ? "linking" : "cloning", workspace_id: null, error: null, agent_configs: [], default_plan: false } });
    } catch (e) {
      const conflict = existingRepo(e);
      update(conflict ? { conflict } : { error: errorText(e) });
    } finally {
      setBusy(false);
    }
  };
  const cancel = async () => {
    if (!job || busy) return;
    setBusy(true);
    try {
      // Lượt clone có thể đã xong trước khi lệnh hủy tới: theo trạng thái máy chủ trả về.
      const next = await cancelRoomClone(job.job_id);
      update(next ? { job: next } : {});
      if (next?.status === "done") actions.current.linked();
    } catch (e) {
      update({ job, error: errorText(e) });
    } finally {
      setBusy(false);
    }
  };
  return { ...state, busy, start, cancel };
}
