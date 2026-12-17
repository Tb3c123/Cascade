import { IconEdit, IconTrash } from "../shared/icons";
import { vi } from "../shared/vi";
import { useRowMenu } from "./useRowMenu";

interface ThreadMenuProps {
  pinned?: boolean;
  isRunning: boolean;
  onTogglePin?: () => void;
  onRename: () => void;
  onDelete: () => void;
  onOpenChange?: (open: boolean) => void;
}

export function ThreadMenu({ pinned, isRunning, onTogglePin, onRename, onDelete, onOpenChange }: ThreadMenuProps) {
  const { open, pos, btnRef, popRef, toggle, pick } = useRowMenu(148, 122, onOpenChange);

  return (
    <>
      <button
        ref={btnRef}
        type="button"
        className="btn icon ghost thread-more"
        aria-label={vi.sidebar.openMenu}
        aria-expanded={open}
        aria-haspopup="menu"
        onClick={(e) => {
          e.stopPropagation();
          toggle();
        }}
      >
        ⋮
      </button>
      {open && (
        <div ref={popRef} className="popover thread-menu" role="menu" style={pos}>
          {onTogglePin && (
            <button
              type="button"
              role="menuitem"
              className={`thread${pinned ? " pin-active" : ""}`}
              onClick={pick(onTogglePin)}
            >
              <span>{pinned ? "★" : "☆"}</span>
              <span>{pinned ? vi.sidebar.unpinThread : vi.sidebar.pinThread}</span>
            </button>
          )}
          <button
            type="button"
            role="menuitem"
            className="thread"
            onClick={pick(onRename)}
          >
            <IconEdit />
            <span>{vi.app.rename}</span>
          </button>
          <button
            type="button"
            role="menuitem"
            className="thread danger-txt"
            disabled={isRunning}
            onClick={pick(onDelete)}
          >
            <IconTrash />
            <span>{vi.app.delete}</span>
          </button>
        </div>
      )}
    </>
  );
}
