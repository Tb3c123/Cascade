import { useEffect, useRef } from "react";
import type { FileSearchItem } from "../api";

interface MentionMenuProps {
  id: string;
  options: FileSearchItem[];
  activeIndex: number;
  onSelect: (item: FileSearchItem) => void;
}

export function MentionMenu({ id, options, activeIndex, onSelect }: MentionMenuProps) {
  const activeRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (options[activeIndex]) activeRef.current?.scrollIntoView({ block: "nearest" });
  }, [activeIndex, options]);

  return (
    <div
      id={id}
      className="slash-menu absolute inset-x-0 bottom-full z-20 mb-2 max-h-[min(18rem,40dvh)] overflow-y-auto rounded-xl border border-[var(--border-strong)] bg-elevated p-1 text-sm shadow-[var(--shadow-md)]"
      role="listbox"
      tabIndex={-1}
      aria-label="Gợi ý tệp và thư mục (@)"
    >
      {options.map((item, i) => (
        <div
          key={item.path}
          ref={i === activeIndex ? activeRef : undefined}
          id={`${id}-${i}`}
          role="option"
          tabIndex={-1}
          aria-selected={i === activeIndex}
          className="cursor-pointer rounded-lg px-2 py-1.5 hover:bg-hover aria-selected:bg-hover"
          onMouseDown={(e) => {
            e.preventDefault();
            onSelect(item);
          }}
        >
          <div className="flex items-center gap-2">
            <strong className="truncate font-mono">{item.is_dir ? `📁 ${item.path}` : item.path}</strong>
          </div>
        </div>
      ))}
    </div>
  );
}
