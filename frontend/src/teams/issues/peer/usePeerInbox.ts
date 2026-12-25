import { useCallback, useEffect, useState } from "react";
import { type PeerInboxItem, listPeerInbox } from "../../../api/peerInbox";
import { errorText } from "../../../api/rooms";
import { pendingPeer } from "./peerModel";

const POLL_MS = 8000;

export interface ApprovedRun { item: PeerInboxItem; threadId: string }

/** Hỏi hộp việc Peer mỗi 8 giây; nhớ việc vừa nhận hoặc bỏ qua để lượt hỏi cũ không đưa lại. */
export function usePeerInbox() {
  const [items, setItems] = useState<PeerInboxItem[]>([]);
  const [approved, setApproved] = useState<ApprovedRun[]>([]);
  const [dismissed, setDismissed] = useState<string[]>([]);
  const [error, setError] = useState("");

  const refresh = useCallback(async () => {
    try {
      setItems(await listPeerInbox());
      setError("");
    } catch (e) {
      setError(errorText(e));
    }
  }, []);
  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => void refresh(), POLL_MS);
    return () => window.clearInterval(timer);
  }, [refresh]);

  const pending = pendingPeer(items).filter((i) => !dismissed.includes(i.run_id) && !approved.some((a) => a.item.run_id === i.run_id));
  const markApproved = (item: PeerInboxItem, threadId: string) => setApproved((list) => [...list, { item, threadId }]);
  const markDismissed = (runId: string) => setDismissed((list) => [...list, runId]);

  return { pending, approved, error, refresh, markApproved, markDismissed };
}

export type PeerInbox = ReturnType<typeof usePeerInbox>;
