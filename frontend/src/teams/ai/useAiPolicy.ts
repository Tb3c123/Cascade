import { useCallback, useEffect, useState } from "react";
import { useAction } from "../useAction";
import { type AiPolicyPatch, type AiPolicyView, getAiPolicy, putAiPolicy } from "./api";

const EVERY = 12_000;

/** Chính sách AI của máy này, dùng chung cho thanh điều khiển và thẻ cấu hình. */
export function useAiPolicy() {
  const [data, setData] = useState<AiPolicyView | null>(null);
  const { busy, error, run } = useAction();
  // Máy chủ bản cũ không có API này: ẩn phần cấu hình, không báo lỗi lặp lại.
  const load = useCallback(() => { getAiPolicy().then(setData).catch(() => {}); }, []);
  useEffect(() => {
    load();
    const timer = window.setInterval(() => { if (!document.hidden) load(); }, EVERY);
    return () => window.clearInterval(timer);
  }, [load]);
  const save = (patch: AiPolicyPatch) => void run(async () => setData(await putAiPolicy(patch)));
  return { data, busy, error, save, setData, run };
}

export type AiPolicyState = ReturnType<typeof useAiPolicy>;
