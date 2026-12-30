import { useContext } from "react";
import { useDockFactory } from "../../factory/useFactory";
import { inFactory } from "../../factory/workers";
import type { CliName, MessageRow, QuestionPrompt, ToolLogEntry, WorkerRunEntry } from "../../api/types";
import { clickedFileRef, extractArtifacts } from "../../shared/fileRefs";
import { splitMarkdownBlocks } from "../../shared/markdown";
import { skillsFor } from "../../shared/messageSkills";
import { RunTimer } from "../../shared/RunTimer";
import { vi } from "../../shared/vi";
import { CodeBlock } from "../CodeBlock";
import { LiveContext } from "../liveContext";
import { ToolLog } from "../tools/ToolLog";
import { extractNoReport, extractSolo, QuestionCard, ReportCard, SoloCard, SubAgentCard, ThinkingBox } from "../widgets";
import { SkillChips } from "../widgets/SkillChips";
import { extractWorkers, normalizeSettledWorkers } from "../workerRuns";

const T_TAG = /\[CASCADE_THINKING\]([\s\S]*?)\[\/CASCADE_THINKING\]/g;
const Q_TAG = /\[CASCADE_QUESTION\]([\s\S]*?)\[\/CASCADE_QUESTION\]/;
function extractThinking(content: string): { clean: string; extracted: string } {
  const parts: string[] = [];
  const clean = content
    .replace(T_TAG, (_, inner: string) => {
      if (inner.trim()) parts.push(inner.trim());
      return "";
    })
    .trimStart();
  return { clean, extracted: parts.join("\n\n") };
}

function extractQuestion(content: string): { text: string; embedded: QuestionPrompt | null } {
  const m = Q_TAG.exec(content);
  if (!m) return { text: content, embedded: null };
  let embedded: QuestionPrompt | null = null;
  try {
    const parsed = JSON.parse(m[1]) as QuestionPrompt;
    if (parsed?.questions?.every((q) => q.options?.every((o) => o.label))) embedded = parsed;
  } catch {
    /* ignore malformed tag */
  }
  return { text: content.replace(Q_TAG, "").trimEnd(), embedded };
}

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function AiBody({ msg, streaming = false, tools = [], workers: liveWorkers, thinking = "", question, isLastAiBeforeUser = false, onAnswerQuestion, onOpenFile }: {
  msg: MessageRow; streaming?: boolean; tools?: ToolLogEntry[]; workers?: WorkerRunEntry[]; thinking?: string;
  question?: QuestionPrompt; isLastAiBeforeUser?: boolean;
  onAnswerQuestion?: (cli: CliName, text: string) => Promise<boolean>; onOpenFile?: (path: string) => void;
}) {
  const cli = msg.cli ?? "agy";
  const { runInfo, skillsByMsg } = useContext(LiveContext);
  const skills = skillsByMsg[msg.id];
  const factory = useDockFactory(msg.thread_id);
  const { clean: noSolo, soloFiles } = extractSolo(msg.content);
  const { clean: noTag, commits } = extractNoReport(noSolo);
  const { clean: content, workers: savedWorkers } = extractWorkers(noTag);
  const workers = normalizeSettledWorkers(liveWorkers?.length ? liveWorkers : savedWorkers, msg.status, streaming);
  const { clean, extracted } = extractThinking(content);
  const { text, embedded } = extractQuestion(clean);
  const thinkingText = thinking || extracted;
  const thinkingStreaming = streaming && !text.trim();
  const activeQuestion = question ?? embedded;
  const artifacts = extractArtifacts(text);
  return <>
    {streaming && runInfo?.run_id === msg.run_id && <RunTimer info={runInfo} detail />}
    {tools.length > 0 && <ToolLog tools={tools} running={streaming} />}
    {(thinkingText || thinkingStreaming) && <ThinkingBox text={thinkingText} streaming={thinkingStreaming} />}
    {/* biome-ignore lint/a11y/useKeyWithClickEvents: Delegate clicks from inner <a> file links. */}
    <div aria-live="polite" aria-atomic="false" onClick={(e) => {
      const hit = clickedFileRef(e.target);
      if (hit) { e.preventDefault(); if (hit.ref) onOpenFile?.(hit.ref); }
    }}>
      {workers.filter((w) => !inFactory(factory, w, msg.created_at)).map((w) => <SubAgentCard key={w.worker_id} worker={w} skills={skillsFor(skills, w.worker_id)} />)}
      {splitMarkdownBlocks(text).map((block, index) => block.kind === "html"
        ? <div key={`${msg.id}-${index}`} className="md-body" dangerouslySetInnerHTML={{ __html: block.html }} />
        : <CodeBlock key={`${msg.id}-${index}`} {...block} />)}
      {streaming && <span className="cursor" />}
    </div>
    <SkillChips skills={skillsFor(skills, null)} />
    {artifacts.length > 0 && onOpenFile && (
      <div className="artifact-cards" aria-label="Tài liệu liên quan">
        {artifacts.map((a) => (
          <button key={a.path} type="button" className="artifact-card" title={a.path} onClick={() => onOpenFile(a.path)}>
            📄 <span>{a.label}</span>
          </button>
        ))}
      </div>
    )}
    {activeQuestion && isLastAiBeforeUser && (
      <QuestionCard prompt={activeQuestion} busy={streaming} onAnswer={(ans) => onAnswerQuestion?.(cli, ans) ?? Promise.resolve(false)} />
    )}
    {commits > 0 && isLastAiBeforeUser && onAnswerQuestion && (
      <ReportCard commits={commits} busy={streaming} onWrite={(t) => onAnswerQuestion(cli, t)} />
    )}
    {soloFiles > 0 && isLastAiBeforeUser && onAnswerQuestion && (
      <SoloCard files={soloFiles} busy={streaming} onReview={(t) => onAnswerQuestion(cli, t)} />
    )}
    {msg.status === "cancelled" && <div className="stopped">{vi.chat.stoppedByUser}</div>}
  </>;
}

/** Tin này có thẻ câu hỏi chờ trả lời không (từ luồng sống hoặc thẻ nhúng). */
export function hasQuestion(msg: MessageRow, live?: QuestionPrompt): boolean {
  return Boolean(live) || extractQuestion(extractThinking(extractWorkers(msg.content).clean).clean).embedded !== null;
}
