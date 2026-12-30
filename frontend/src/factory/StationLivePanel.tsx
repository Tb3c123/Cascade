import { useEffect, useRef } from "react";
import { CodeBlock } from "../chat/CodeBlock";
import { SkillChips } from "../chat/widgets/SkillChips";
import { splitMarkdownBlocks } from "../shared/markdown";
import { isStalled } from "../shared/observability";
import { useClock } from "../shared/useClock";
import { viLive } from "../shared/vi.live";
import { fx } from "./text";
import type { StationWorker } from "./workers";
import "./factoryLive.css";

/** Nội dung của thẻ worker, hiện ngay trong ngăn Soi trạm. */
export function StationLivePanel({ entry: { worker, skills } }: { entry: StationWorker }) {
  const running = worker.status === "running";
  const now = useClock(running);
  const box = useRef<HTMLDivElement>(null);
  // Đang chạy thì bám đáy luồng để thấy việc mới nhất.
  // biome-ignore lint/correctness/useExhaustiveDependencies: chữ mới là lý do cuộn lại.
  useEffect(() => {
    if (running && box.current) box.current.scrollTop = box.current.scrollHeight;
  }, [running, worker.text, worker.thinking]);
  return (
    <div className="fx-live">
      {running && isStalled(worker, now) && <p className="fx-stalled" role="alert">⚠ {viLive.stalled}</p>}
      <SkillChips skills={skills} />
      {worker.prompt && <details><summary>{fx.prompt}</summary><div className="fx-stream fx-prompt">{worker.prompt}</div></details>}
      <details open={running}>
        <summary>{fx.stream}</summary>
        <div className="fx-stream" ref={box}>
          {worker.thinking && <pre className="fx-thinking">{worker.thinking}</pre>}
          {splitMarkdownBlocks(worker.text).map((block, index) => block.kind === "html"
            ? <div key={`${worker.worker_id}-${index}`} className="md-body" dangerouslySetInnerHTML={{ __html: block.html }} />
            : <CodeBlock key={`${worker.worker_id}-${index}`} {...block} />)}
          {!worker.thinking && !worker.text && <p className="fx-note">{fx.noStream}</p>}
        </div>
      </details>
    </div>
  );
}
