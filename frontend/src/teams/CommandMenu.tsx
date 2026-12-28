import { type KeyboardEvent, useState } from "react";
import { type CommandHint, matchCommandMenu } from "./chatCommand";

/** Popup lệnh ở đầu dòng: ↑/↓ chọn, Enter/Tab chèn, Esc đóng. */
export function useCommandMenu(enabled: boolean, body: string, caret: number, onPick: (text: string, caret: number) => void) {
  const [dismissed, setDismissed] = useState(false);
  const [index, setIndex] = useState(0);
  const options = (enabled && !dismissed && matchCommandMenu(body.slice(0, caret))) || [];
  const active = Math.min(index, options.length - 1);
  const pick = (c: CommandHint) => {
    onPick(`${c.name} ${body.slice(caret).trimStart()}`, c.name.length + 1);
    setIndex(0);
  };
  return {
    options, active, pick,
    type: () => { setDismissed(false); setIndex(0); },
    /** `true` nếu phím đã được popup xử lý. */
    onKey: (e: KeyboardEvent) => {
      if (options.length === 0) return false;
      if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); setDismissed(true); return true; }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setIndex((active + (e.key === "ArrowDown" ? 1 : options.length - 1)) % options.length);
        return true;
      }
      if (e.shiftKey || (e.key !== "Enter" && e.key !== "Tab")) return false;
      e.preventDefault();
      pick(options[active]);
      return true;
    },
  };
}

export function CommandMenu({ menu }: { menu: ReturnType<typeof useCommandMenu> }) {
  if (menu.options.length === 0) return null;
  return (
    <ul className="tm-suggest" aria-label="Gợi ý lệnh">
      {menu.options.map((c, i) => (
        <li key={c.name}>
          <button type="button" className={i === menu.active ? "tm-active" : undefined} onMouseDown={(e) => e.preventDefault()} onClick={() => menu.pick(c)}>
            <b>{c.name}</b> <span className="tm-muted">{c.hint}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}
