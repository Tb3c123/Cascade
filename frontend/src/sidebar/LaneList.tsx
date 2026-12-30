import type { ReactNode } from "react";
import type { ThreadRow } from "../api";
import { fx } from "../factory/text";
import { vi } from "../shared/vi";
import { splitLanes } from "./threadList";

interface Props {
  items: ThreadRow[];
  row: (t: ThreadRow) => ReactNode;
  /** Đang lọc: nhóm trống nghĩa là không khớp, chưa chắc dự án chưa có. */
  searching?: boolean;
  onCreateChat?: () => void;
  onCreateFactory?: () => void;
}

/** Mỗi dự án luôn có đủ hai nhóm Trao đổi và Factory, kể cả khi trống. */
export function LaneList({ items, row, searching, onCreateChat, onCreateFactory }: Props) {
  const { chat, factory } = splitLanes(items);
  const lane = (name: string, list: ThreadRow[], empty: string, label: string, onCreate?: () => void) => (
    <section className="lane" aria-label={name}>
      <div className="lane-head">
        <span>{name}</span>
        {onCreate && <button type="button" className="lane-add" aria-label={label} title={label} onClick={onCreate}>+ {name}</button>}
      </div>
      {list.map(row)}
      {list.length === 0 && <div className="lane-empty">{searching ? vi.sidebar.emptySearch : empty}</div>}
    </section>
  );
  return <>
    {lane(fx.laneChat, chat, fx.emptyChat, fx.newChat, onCreateChat)}
    {lane(fx.laneFactory, factory, fx.emptyFactory, fx.newFactory, onCreateFactory)}
  </>;
}
