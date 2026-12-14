export interface ThinkingBoxProps {
  text: string;
  streaming?: boolean;
  elapsedSec?: number;
}

export function ThinkingBox({ text, streaming = false, elapsedSec }: ThinkingBoxProps) {
  const label = streaming
    ? elapsedSec != null
      ? `Đang suy nghĩ... (${elapsedSec}s)`
      : "Đang suy nghĩ..."
    : "Quá trình suy nghĩ";
  return (
    <details className="thinking-box" open={streaming}>
      <summary>{label}</summary>
      <pre className="thinking-body">{text}</pre>
    </details>
  );
}
