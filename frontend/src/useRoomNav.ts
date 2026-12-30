import { useRef, useState } from "react";
import type { NotificationItem } from "./api/notifications";
import type { AppView } from "./useKanboardRunner";

/** Yêu cầu mở phòng (theo Project, hoặc đúng phòng/kênh/Issue); `nonce` để bấm lại vẫn kích hoạt. */
export type RoomRequest = { nonce: number } & ({ workspaceId: string } | { hostUrl: string; roomId: string; channelId?: string; issueId?: string });

/** Các lối mở Teams Room, tạo Thread Factory và đi tới đích của một thông báo. */
export function useRoomNav(setView: (view: AppView) => void, closeMenu: () => void, refresh: () => void,
  draft: {
    startDraft: (workspaceId: string) => void; setDraftMode: (mode: "plan") => void;
    createAndSelect: (workspaceId: string, title: undefined, extra: { workflow: "factory" }) => Promise<string>;
  }) {
  const creatingFactory = useRef(false);
  const [request, setRequest] = useState<RoomRequest | null>(null);
  const show = (next: RoomRequest | null) => { closeMenu(); setRequest(next); setView("teams"); };
  return {
    request,
    openTeams: () => show(null),
    /** Tạo ngay Thread Factory của Dự án. Tên mặc định để máy chủ tự đặt theo tin đầu; bấm đúp chỉ tạo một. */
    createFactory: async (workspaceId: string) => {
      if (creatingFactory.current) return;
      creatingFactory.current = true;
      closeMenu();
      setView("chat");
      try { await draft.createAndSelect(workspaceId, undefined, { workflow: "factory" }); }
      finally { creatingFactory.current = false; }
    },
    /** Dự án cục bộ vừa đổi: tải lại Sidebar; có id thì mở chat nháp ở Dự án đó. */
    openWorkspace: (id?: string, plan?: boolean) => {
      refresh();
      if (!id) return;
      closeMenu();
      draft.startDraft(id);
      if (plan) draft.setDraftMode("plan");
      setView("chat");
    },
    openProject: (workspaceId: string) => show({ workspaceId, nonce: Date.now() }),
    openNotification: (n: NotificationItem, openThread: (id: string) => void) => {
      if (n.thread_id) openThread(n.thread_id);
      else if (n.room_id) show({ nonce: Date.now(), hostUrl: n.host_url ?? "", roomId: n.room_id, channelId: n.channel_id || undefined, issueId: n.issue_id || undefined });
    },
  };
}
