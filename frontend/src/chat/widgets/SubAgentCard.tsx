import type { WorkerRunEntry } from "../../api/types";
import { splitMarkdownBlocks } from "../../shared/markdown";
import { vi } from "../../shared/vi";
import { CodeBlock } from "../CodeBlock";
import { ThinkingBox } from "./ThinkingBox";

export function SubAgentCard({ worker }: { worker: WorkerRunEntry }) {
  const running = worker.status === "running";
  return (
    <details className="worker-card" open={running}>
      <summary>
        <span className={`dot c-${worker.cli}`} />
        <b>{worker.cli}</b>
        <span className="worker-role">{worker.role}</span>
        <span className="worker-status" data-status={worker.status}>
          {vi.chat.workerStatus[worker.status]}
        </span>
      </summary>
      {(worker.thinking || running) && (
        <ThinkingBox text={worker.thinking} streaming={running && !worker.text.trim()} />
      )}
      {splitMarkdownBlocks(worker.text).map((block, index) =>
        block.kind === "html" ? (
          <div
            key={`${worker.worker_id}-${index}`}
            className="md-body"
            dangerouslySetInnerHTML={{ __html: block.html }}
          />
        ) : (
          <CodeBlock key={`${worker.worker_id}-${index}`} {...block} />
        ),
      )}
    </details>
  );
}
