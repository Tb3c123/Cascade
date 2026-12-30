import { Fragment, useEffect, useRef } from "react";
import { permissionLabel, stageLabel } from "../settings/roles/text";
import { type MentionOption, roleHandle } from "./roleMention";

interface MentionMenuProps {
  id: string;
  options: MentionOption[];
  activeIndex: number;
  onSelect: (option: MentionOption) => void;
}

const GROUP = { role: "Vai trò (@vai)", file: "Tệp & thư mục" } as const;

function Row({ option }: { option: MentionOption }) {
  if (option.kind === "file") {
    const { path, is_dir } = option.item;
    return <strong className="truncate font-mono">{is_dir ? `📁 ${path}` : path}</strong>;
  }
  const { role } = option;
  return (
    <>
      <strong className="truncate font-mono text-[var(--primary)]">@{roleHandle(role)}</strong>
      <span className="min-w-0 flex-1 truncate">{role.name}</span>
      <span className="hidden text-xs text-[var(--text-3)] sm:inline">{stageLabel[role.stage]}</span>
      <span className="flex-none rounded-full border border-[var(--border-strong)] px-2 text-xs text-[var(--text-2)]">
        {permissionLabel[role.permission]}
      </span>
    </>
  );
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
      aria-label="Gợi ý vai trò, tệp và thư mục (@)"
    >
      {options.map((option, i) => (
        <Fragment key={option.kind === "role" ? `r:${option.role.id}` : `f:${option.item.path}`}>
          {option.kind !== options[i - 1]?.kind && (
            <div className="px-2 py-1 text-xs font-semibold text-[var(--text-3)]" role="presentation">{GROUP[option.kind]}</div>
          )}
          <div
            ref={i === activeIndex ? activeRef : undefined}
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
              <Row option={option} />
            </div>
          </div>
        </Fragment>
      ))}
    </div>
  );
}
