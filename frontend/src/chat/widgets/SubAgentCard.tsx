import type { WorkerRunEntry } from "../../api/types";
import { useInFactory } from "../../factory/useFactory";
import { splitMarkdownBlocks } from "../../shared/markdown";
import type { MessageSkill } from "../../shared/observability";
import { vi } from "../../shared/vi";
import { CodeBlock } from "../CodeBlock";
import { SkillChips } from "./SkillChips";
import { ThinkingBox } from "./ThinkingBox";
import { WorkerMeter } from "./WorkerMeter";
import { WorkerStop } from "./WorkerStop";
import "./worker.css";

export function SubAgentCard({ worker, skills = [] }: { worker: WorkerRunEntry; skills?: MessageSkill[] }) {
  const running = worker.status === "running";
  // Worker của dây chuyền đã có Dock theo dõi: đóng gọn để chat không ngợp sau nhiều vòng.
  const inFactory = useInFactory(worker.worker_id);
  const meta = `${worker.role} · ${worker.model || worker.cli} · ${worker.cli}`;
  return (
    <details className="worker-card" open={running && !inFactory}>
      <summary>
        <span className={`dot c-${worker.cli}`} />
        <b>{worker.cli}</b>
        <span className="worker-role">{worker.role}</span>
        {worker.model && <span className="worker-model">{worker.model}</span>}
        <span className="worker-status" data-status={worker.status}>
          {vi.chat.workerStatus[worker.status]}
        </span>
        <WorkerMeter worker={worker} />
      </summary>
      {running && <WorkerStop workerId={worker.worker_id} role={worker.role} />}
      <SkillChips skills={skills} />
      {worker.prompt && (
        <div className="worker-bubble prompt">
          <div className="worker-meta">
            {meta} · {vi.chat.workerPrompt}
          </div>
          <div className="worker-prompt">{worker.prompt}</div>
        </div>
      )}
      <div className="worker-bubble reply">
        <div className="worker-meta">
          {meta} · {vi.chat.workerReply}
        </div>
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
      </div>
    </details>
  );
}
