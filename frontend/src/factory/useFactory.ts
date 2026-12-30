import { useCallback, useEffect, useState, useSyncExternalStore } from "react";
import { ApiError } from "../api/client";
import { getFactory } from "./api";
import { isFinished } from "./model";
import { clearFactory, publishFactory, readFactory, subscribe } from "./store";
import { isDockHidden } from "./useDockOpen";

const POLL_MS = 5000;

/** Ảnh chụp dây chuyền của thread: tải khi đổi thread, sau đó SSE đẩy vào kho. */
export function useFactory(threadId: string | null, streaming: boolean) {
  const factory = useSyncExternalStore(subscribe, () => readFactory(threadId));
  const [failedThread, setFailed] = useState<string | null>(null);
  const reload = useCallback(async () => {
    if (!threadId) return;
    const before = readFactory(threadId);
    try {
      const next = await getFactory(threadId);
      if (next) publishFactory(next); else clearFactory(threadId, before);
      setFailed(null);
    } catch (e) {
      // 404: máy chủ chưa có dây chuyền cho thread này, coi như rỗng.
      setFailed(e instanceof ApiError && e.status === 404 ? null : threadId);
    }
  }, [threadId]);
  // Lượt chat vừa bắt đầu hoặc kết thúc đều có thể đã đổi dây chuyền.
  // biome-ignore lint/correctness/useExhaustiveDependencies: `streaming` chỉ dùng để tải lại.
  useEffect(() => { void reload(); }, [reload, streaming]);
  // Không có luồng SSE mà dây chuyền chưa xong thì hỏi lại định kỳ.
  const watch = !!factory && !isFinished(factory) && !streaming;
  useEffect(() => {
    if (!watch) return;
    const timer = window.setInterval(() => { if (!document.hidden) void reload(); }, POLL_MS);
    return () => window.clearInterval(timer);
  }, [watch, reload]);
  return { factory, loadFailed: failedThread !== null && failedThread === threadId, reload };
}

/** Phiên mà Dock đang cho xem; người dùng đã ẩn Dock thì trả `null` để thẻ worker hiện lại trong chat. */
export const useDockFactory = (threadId: string) =>
  useSyncExternalStore(subscribe, () => {
    const factory = readFactory(threadId);
    return factory && isFinished(factory) && isDockHidden(factory.session_id) ? null : factory;
  });
