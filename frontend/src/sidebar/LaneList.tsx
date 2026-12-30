import type { ReactNode } from "react";
import type { ThreadRow } from "../api";
import { fx } from "../factory/text";
import { splitLanes } from "./threadList";

/** Dự án chưa có Thread Factory thì giữ danh sách phẳng, không thêm tiêu đề. */
export function LaneList({ items, row }: { items: ThreadRow[]; row: (t: ThreadRow) => ReactNode }) {
  const { chat, factory } = splitLanes(items);
  if (!factory.length) return <>{chat.map(row)}</>;
  const lane = (name: string, list: ThreadRow[]) => list.length > 0 && (
    <fieldset className="lane">
      <legend className="lane-head">{name}</legend>
      {list.map(row)}
    </fieldset>
  );
  return <>{lane(fx.laneChat, chat)}{lane(fx.laneFactory, factory)}</>;
}
