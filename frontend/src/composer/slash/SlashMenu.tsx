import { useEffect, useRef } from "react";
import type { SlashItem } from "../../api/types";

interface SlashMenuProps {
  id: string;
  options: SlashItem[];
  activeIndex: number;
  onSelect: (option: SlashItem) => void;
}

export function SlashMenu({ id, options, activeIndex, onSelect }: SlashMenuProps) {
  const activeOption = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (options[activeIndex]) activeOption.current?.scrollIntoView({ block: "nearest" });
  }, [activeIndex, options]);

  return (
    <div
      id={id}
      className="slash-menu absolute inset-x-0 bottom-full z-20 mb-2 max-h-[min(18rem,40dvh)] overflow-y-auto rounded-xl border border-[var(--border-strong)] bg-elevated p-1 text-sm shadow-[var(--shadow-md)]"
      role="listbox"
      tabIndex={-1}
      aria-label="Lệnh CLI"
    >
      {options.map((option, i) => (
        <div
          key={JSON.stringify([option.source, option.kind, option.name, option.path])}
          ref={i === activeIndex ? activeOption : undefined}
          id={`${id}-${i}`}
          role="option"
          tabIndex={-1}
          aria-selected={i === activeIndex}
          className="cursor-pointer rounded-lg px-2 py-1.5 hover:bg-hover aria-selected:bg-hover"
          onMouseDown={(e) => {
            e.preventDefault();
            onSelect(option);
          }}
        >
          <div className="flex items-center gap-2">
            <strong className="truncate font-mono">/{option.name}</strong>
            <span className="rounded-full border border-border px-2 text-xs text-text-2">{option.source}</span>
            <span className="text-xs text-text-3">{option.kind}</span>
          </div>
          <div className="truncate text-xs text-text-2">{option.description}</div>
        </div>
      ))}
    </div>
  );
}
