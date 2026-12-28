import { useCallback, useEffect, useRef, useState } from "react";
import type { RoomChannelItem, RoomTarget, RoomWsEvent } from "../api/rooms";
import { ChannelModal } from "./ChannelModal";
import { channelLabel, defaultChannelId } from "./channelModel";

interface Props {
  room: RoomTarget;
  /** Toàn bộ kênh của phòng (để biết kênh mặc định) và các kênh còn hiện trên dải chip. */
  channels: RoomChannelItem[]; visible: RoomChannelItem[];
  currentId: string; badges: Record<string, number>; host: boolean;
  onPick: (id: string) => void; apply: (ev: RoomWsEvent) => void;
}

/** Dải chip chọn kênh (cuộn ngang 1 dòng) và dòng mô tả; chỉ Host được tạo, sửa, lưu trữ. */
export function ChannelBar({ room, channels, visible, currentId, badges, host, onPick, apply }: Props) {
  const [modal, setModal] = useState<"new" | "edit" | null>(null);
  const close = useCallback(() => setModal(null), []);
  const list = useRef<HTMLDivElement>(null);
  const current = channels.find((c) => c.id === currentId);
  const description = current?.description?.trim();
  const archived = !!current?.archived_at;

  // biome-ignore lint/correctness/useExhaustiveDependencies: đưa chip đang chọn vào tầm nhìn khi đổi kênh.
  useEffect(() => { list.current?.querySelector('[aria-pressed="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" }); }, [currentId]);

  return (
    <div className="tm-channels">
      <div className="tm-chanbar">
        <div ref={list} className="tm-chanlist" role="group" aria-label="Kênh chat">
          {visible.map((c) => (
            <button type="button" key={c.id} className={`tm-chan${c.archived_at ? " off" : ""}`} aria-pressed={c.id === currentId}
              title={c.archived_at ? "Đã lưu trữ, còn @ping chờ trả lời" : c.description || undefined} onClick={() => onPick(c.id)}>
              <span className="tm-channame">{channelLabel(c.name)}</span>
              {!!badges[c.id] && <span className="tm-badge" title="@ping đang chờ">{badges[c.id]}</span>}
            </button>
          ))}
        </div>
        {host && (
          <button type="button" className="tm-chan add" aria-label="Kênh mới" onClick={() => setModal("new")}>
            <span className="tm-long">+ Kênh mới</span><span className="tm-short">+ Kênh</span>
          </button>
        )}
      </div>
      {(description || archived || (host && current)) && (
        <div className="tm-chandesc">
          <p className="tm-muted" title={description}>{[archived && "Đã lưu trữ", description].filter(Boolean).join(" · ")}</p>
          {host && current && (
            <button type="button" className="btn ghost tm-chanedit" aria-label="Sửa hoặc lưu trữ kênh" onClick={() => setModal("edit")}>
              <span className="tm-long">Sửa / Lưu trữ</span><span className="tm-short" aria-hidden="true">⚙</span>
            </button>
          )}
        </div>
      )}
      {host && modal && (
        <ChannelModal room={room} channel={modal === "edit" ? current : undefined} isDefault={currentId === defaultChannelId(channels)}
          onClose={close} onSaved={(channel) => {
            apply({ type: modal === "new" ? "channel_created" : "channel_updated", channel });
            if (modal === "new") onPick(channel.id);
            close();
          }} />
      )}
    </div>
  );
}
