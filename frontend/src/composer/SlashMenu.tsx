import { useEffect, useRef } from "react";
import type { SlashItem } from "../api/types";
import type { SlashGroupSummary } from "./slashGroups";

interface SlashMenuProps {
  id: string;
  mode: "groups" | "items";
  options: SlashItem[] | SlashGroupSummary[];
  activeIndex: number;
  onSelect: (option: SlashItem | SlashGroupSummary) => void;
}

export function SlashMenu({ id, mode, options, activeIndex, onSelect }: SlashMenuProps) {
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
      aria-label={mode === "groups" ? "Nhóm lệnh và kỹ năng" : "Lệnh và kỹ năng"}
    >
      {options.map((option, i) => {
        const isItem = "name" in option;
        return (
          <div
            key={isItem ? JSON.stringify([option.source, option.kind, option.name, option.path]) : option.group}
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
              <strong className="truncate font-mono">/{isItem ? option.name : option.group}</strong>
              {!isItem && <span className="truncate text-xs text-text-2">{option.label}</span>}
              <span className="rounded-full border border-border px-2 text-xs text-text-2">
                {isItem ? option.source : option.count}
              </span>
              {isItem && <span className="text-xs text-text-3">{option.kind}</span>}
            </div>
            <div className="truncate text-xs text-text-2">{option.description}</div>
          </div>
        );
      })}
    </div>
  );
}
