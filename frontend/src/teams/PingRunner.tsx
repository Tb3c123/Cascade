import { useState } from "react";
import { type GitTargetInput, type RunChoice, runHostPing, runPeerPing } from "../api/roomV2";
import type { PingStatus, RoomMessage } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { RunPicker } from "./RunPicker";
import type { RoomEntry } from "./TeamsView";
import { useAction } from "./useAction";

interface Props { room: RoomEntry; messageId: string; body: string; git: GitTargetInput; status?: PingStatus; targetKind?: RoomMessage["target_kind"]; workspaces: WorkspaceInfo[]; workspaceId?: string | null; onOpenThread: (id: string) => void }

/** "Chạy bằng AI": chạy tin ping bằng CLI cục bộ rồi mở phiên chạy. */
export function PingRunner({ room, messageId, body, git, status, targetKind, workspaces, workspaceId, onOpenThread }: Props) {
  const [open, setOpen] = useState(false);
  const [threadId, setThreadId] = useState("");
  const { busy, error, run } = useAction();
  const start = (choice: RunChoice) => void run(async () => {
    const res = await (room.joinedId ? runPeerPing(messageId, choice, { body, git }) : runHostPing(room.roomId, messageId, choice));
    setThreadId(res.thread_id);
    setOpen(false);
  });
  // Đang làm hoặc đã trả lời thì không cho chạy lại; chạy lỗi (về "Đã nhận") thì thử lại được.
  const runnable = status !== "working" && status !== "replied";
  return <>
    {threadId && <button type="button" className="btn tm-outline" onClick={() => onOpenThread(threadId)}>Mở phiên chạy</button>}
    {runnable && <button type="button" className={`btn ${targetKind === "ai" ? "primary" : targetKind === "human" ? "ghost" : "tm-outline"}`} aria-expanded={open} onClick={() => setOpen(!open)}>Chạy bằng AI</button>}
    {runnable && open && <RunPicker workspaces={workspaces} workspaceId={workspaceId} required={!!room.joinedId} busy={busy} label="Chạy trên máy này" onRun={start} />}
    {error && <span role="alert" className="tm-error">{error}</span>}
  </>;
}
