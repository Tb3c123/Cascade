import { useState } from "react";
import type { ToolLogEntry } from "../api/types";
import { IconChevron } from "../shared/icons";
import { vi } from "../shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ToolLog({ tools, running = false }: { tools: ToolLogEntry[]; running?: boolean }) {
  const [open, setOpen] = useState(false);
  return <div className="tool-log">
    <button type="button" className="tool-log-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
      <IconChevron className="i chev" />{running ? vi.chat.toolsRunning : vi.chat.toolsRan(tools.length, "0,1")}
    </button>
    {open && <ol>{tools.map((tool) => {
      const bad = /error|fail/i.test(tool.phase);
      const done = /done|complete|success|end/i.test(tool.phase);
      return <li key={tool.tool_id}>
        <span className={bad ? "s-danger" : done ? "s-ok" : "s-warn"}>{bad ? "×" : done ? "✓" : "!"}</span>
        <span title={tool.summary}><b>{tool.name}</b> {tool.summary}</span><span className="num">{tool.phase}</span>
      </li>;
    })}</ol>}
  </div>;
}
