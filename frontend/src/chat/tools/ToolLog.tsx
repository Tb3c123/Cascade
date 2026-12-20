import { useState } from "react";
import type { ToolLogEntry } from "../../api/types";
import { IconChevron } from "../../shared/icons";
import { vi } from "../../shared/vi";
import { toolDuration, toolState, totalDuration } from "./toolTiming";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function ToolLog({ tools, running = false }: { tools: ToolLogEntry[]; running?: boolean }) {
  const [open, setOpen] = useState(running);
  return <div className="tool-log">
    <button type="button" className={`tool-log-toggle${running ? " is-running" : ""}`} aria-expanded={open} onClick={() => setOpen(!open)}>
      <IconChevron className="i chev" />{running ? vi.chat.toolsRunning : vi.chat.toolsRan(tools.length, totalDuration(tools))}
    </button>
    {open && <ol>{tools.map((tool) => {
      const state = toolState(tool.phase);
      return <li key={tool.tool_id}>
        <span className={state === "bad" ? "s-danger" : state === "ok" ? "s-ok" : "s-warn"}>{state === "bad" ? "×" : state === "ok" ? "✓" : "!"}</span>
        <span title={tool.summary}><b>{tool.name}</b> {tool.summary}</span><span className="num" title={tool.phase}>{toolDuration(tool) || tool.phase}</span>
      </li>;
    })}</ol>}
  </div>;
}
