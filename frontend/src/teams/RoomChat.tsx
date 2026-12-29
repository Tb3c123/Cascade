import { useEffect, useMemo, useState } from "react";
import { ApiError } from "../api/client";
import { roomApi } from "../api/roomIssues";
import { type RoomChannelItem, type RoomSnapshot, type RoomWsEvent, errorText, sendMessage } from "../api/rooms";
import type { WorkspaceInfo } from "../api/types";
import { PlanActions } from "./ai/PlanActions";
import { aiState, composerMembers } from "./ai/model";
import { ChannelBar } from "./ChannelBar";
import { ChannelPane } from "./ChannelPane";
import type { Extras } from "./MessageForm";
import { PingRunner } from "./PingRunner";
import type { RoomEntry } from "./TeamsView";
import type { RoomFocus } from "./useRoomRequest";
import { channelLabel, defaultChannelId, pingsByChannel, visibleChannels } from "./channelModel";
import { commandIssue } from "./chatCommand";
import { pendingPings } from "./pingModel";

interface Props {
  room: RoomEntry; snap: RoomSnapshot; active: boolean; selfId: string; workspaces: WorkspaceInfo[]; workspaceId?: string | null;
  apply: (ev: RoomWsEvent) => void; onOpenThread: (id: string) => void;
  /** Kênh được yêu cầu mở từ thông báo; `onChannel` báo lại kênh đang chọn. */
  focus?: RoomFocus | null; onChannel: (id: string) => void;
}

/** Chat đa máy theo kênh: `@ping` đích danh, ảnh đính kèm, `/viec` tạo Issue, tự làm tin ping máy mình. */
export function RoomChat({ room, snap, active, selfId, workspaces, workspaceId, apply, onOpenThread, focus, onChannel }: Props) {
  // Mở từ thông báo thì vào thẳng kênh đó, không lướt qua kênh mặc định (chuông sẽ đọc nhầm).
  const [picked, setPicked] = useState(focus?.channelId ?? "");
  const [opened, setOpened] = useState<string[]>([]);
  const [note, setNote] = useState("");
  const [wanted, setWanted] = useState(focus?.channelId ?? "");
  const git = { git_repo_url: snap.room.git_repo_url ?? "", git_base_branch: snap.room.git_base_branch ?? "", git_push_mode: snap.room.git_push_mode ?? "branch" };
  const messages = useMemo(() => snap.messages.filter((m) => !m.issue_id), [snap.messages]);
  const attach = !!snap.features?.includes("attachments");
  // Host bản cũ chỉ có 1 kênh: ẩn dải chip và hiện mọi tin như trước.
  const multi = !!snap.features?.includes("channels");
  const pings = pendingPings(messages, selfId);
  const visible = multi ? visibleChannels(snap.channels, pings, wanted) : snap.channels.slice(0, 1);
  const currentId = visible.some((c) => c.id === picked) ? picked : defaultChannelId(snap.channels);
  // Kênh đã mở thì gắn sẵn (ẩn đi) để giữ tin đang soạn; kênh chưa mở thì chưa dựng.
  const panes = multi ? snap.channels.filter((c) => c.id === currentId || opened.includes(c.id)) : visible;
  const pick = (id: string) => {
    setNote("");
    setWanted("");
    setOpened((list) => [...new Set([...list, currentId, id])]);
    setPicked(id);
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: chỉ chạy khi có yêu cầu mở mới.
  useEffect(() => {
    if (!focus?.channelId) return;
    pick(focus.channelId);
    setWanted(focus.channelId);
  }, [focus?.nonce]);
  useEffect(() => { onChannel(currentId); }, [currentId, onChannel]);
  // Màn hẹp: gợi ý ngắn để không bị cắt cụt trong ô một hàng.
  const narrow = window.matchMedia("(max-width: 768px)").matches;
  const hint = (c: RoomChannelItem) => {
    const tools = `(@ ping máy, /viec tạo việc${attach ? ", dán ảnh Ctrl+V" : ""})`;
    if (!multi) return narrow ? "Nhắn… (@ hoặc /viec)" : `Nhắn cả phòng… ${tools}`;
    return narrow ? `Nhắn ${channelLabel(c.name)}…` : `Nhắn trong ${channelLabel(c.name)}… ${tools}`;
  };

  const post = async (channelId: string, req: Extras & { body: string }) => {
    setNote("");
    const message = await sendMessage(room, { ...req, channel_id: channelId });
    apply({ type: "message_created", message });
    // Kênh vừa bị lưu trữ: Host chuyển tin về kênh mặc định.
    const moved = multi && message.channel_id !== channelId && snap.channels.find((c) => c.id === message.channel_id);
    if (moved) setNote(`Tin đã chuyển vào ${channelLabel(moved.name)}`);
  };
  const createIssue = async (channelId: string, args: string, { target_member_id, target_kind, ...extras }: Extras) => {
    if (!snap.issues) throw new ApiError(0, "old_host", "Máy Host đang chạy bản cũ, chưa có Bảng việc.");
    const target = snap.members.find((m) => m.id === target_member_id);
    const draft = commandIssue(args, target?.display_name, snap.messages.find((m) => m.id === extras.reply_to_id));
    const issue = await roomApi.createIssue(room, { ...draft, status: "todo", channel_id: channelId, branch: extras.branch, assignee_member_id: target?.id, assignee_label: target?.display_name });
    apply({ type: "issue_upserted", issue });
    // Issue đã tạo: lỗi gửi thông báo không được ném ra, để người dùng không gửi lại rồi sinh việc trùng.
    try {
      await post(channelId, { ...extras, body: `Đã tạo việc ${issue.code}: ${issue.title}` });
    } catch (e) {
      setNote(`Đã tạo việc ${issue.code} nhưng chưa gửi được tin thông báo: ${errorText(e)}`);
    }
  };

  return (
    <div className="tm-fill">
      {multi && <ChannelBar room={room} channels={snap.channels} visible={visible} currentId={currentId} badges={pingsByChannel(pings)} host={!room.joinedId} onPick={pick} apply={apply} />}
      {panes.map((c) => (
        <ChannelPane key={c.id} room={room} hidden={c.id !== currentId} active={active && c.id === currentId}
          messages={multi ? messages.filter((m) => m.channel_id === c.id) : messages} lookup={snap.messages}
          members={composerMembers(snap)} online={snap.online_member_ids} selfId={selfId} workspaceId={workspaceId}
          placeholder={hint(c)} attach={attach} note={c.id === currentId ? note : ""}
          actions={(m) => !!selfId && m.target_member_id === selfId && m.member_id !== selfId && (
            m.hold === "plan_ready" && aiState(m) === "paused_waiting_human"
              ? <PlanActions room={room} message={m} onOpenThread={onOpenThread} />
              : <PingRunner room={room} messageId={m.id} body={m.body} git={git} status={m.ping_status} targetKind={m.target_kind} workspaces={workspaces} workspaceId={workspaceId} onOpenThread={onOpenThread} />
          )}
          onSend={(req) => post(c.id, req)} onCreateIssue={(args, extras) => createIssue(c.id, args, extras)} />
      ))}
    </div>
  );
}
