import { IconFolder, IconLink, IconPlus, IconTrash } from "../shared/icons";
import { vi } from "../shared/vi";
import { useRowMenu } from "./useRowMenu";

interface ProjectMenuProps {
  name: string;
  count: number;
  onCreateThread: () => void;
  onEditFolder?: () => void;
  onDeleteProject?: () => void;
  onOpenRoom?: () => void;
}

/** Nút duy nhất của hàng dự án: mặc định là số hội thoại, rê chuột hoặc focus đổi thành ⋮. */
export function ProjectMenu({ name, count, onCreateThread, onEditFolder, onDeleteProject, onOpenRoom }: ProjectMenuProps) {
  const { open, pos, btnRef, popRef, toggle, pick } = useRowMenu(192, 144);
  const total = vi.sidebar.threadCount(count);
  return (
    <>
      <button
        ref={btnRef}
        type="button"
        className={`btn icon ghost proj-menu-btn num${count === 0 ? " zero" : ""}`}
        aria-label={`${name}: ${total}. ${vi.sidebar.openMenu}`}
        title={total}
        aria-expanded={open}
        aria-haspopup="menu"
        onClick={toggle}
      >
        <span className="proj-count">{count}</span>
        <span className="proj-dots" aria-hidden="true">⋮</span>
      </button>
      {open && (
        <div ref={popRef} className="popover thread-menu proj-menu" role="menu" style={pos}>
          <button type="button" role="menuitem" className="thread" onClick={pick(onCreateThread)}>
            <IconPlus />
            <span>{vi.sidebar.newThread}</span>
          </button>
          {onOpenRoom && (
            <button type="button" role="menuitem" className="thread" onClick={pick(onOpenRoom)}>
              <IconLink />
              <span>Teams Room</span>
            </button>
          )}
          {onEditFolder && (
            <button type="button" role="menuitem" className="thread" onClick={pick(onEditFolder)}>
              <IconFolder />
              <span>{vi.sidebar.editFolder}</span>
            </button>
          )}
          {onDeleteProject && (
            <button type="button" role="menuitem" className="thread danger-txt" onClick={pick(onDeleteProject)}>
              <IconTrash />
              <span>{vi.sidebar.deleteProject}</span>
            </button>
          )}
        </div>
      )}
    </>
  );
}
