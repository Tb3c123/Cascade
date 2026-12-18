import type { Change } from "./api";
import { kitVi } from "./text";

const SHOW = 12;

/** Danh sách tệp gọn: hiện tối đa 12 dòng, phần còn lại gộp thành một dòng. */
export function ChangeList({ items }: { items: Change[] }) {
  if (!items.length) return null;
  return (
    <ul className="kit-files">
      {items.slice(0, SHOW).map((c) => <li key={c.path}><code>{c.status}</code> {c.path}</li>)}
      {items.length > SHOW && <li className="kit-dim">{kitVi.more(items.length - SHOW)}</li>}
    </ul>
  );
}
