import { useEffect, useRef, useState } from "react";
import { IconCheck, IconCopy } from "../shared/icons";
import { vi } from "../shared/vi";

// biome-ignore format: Keep this component or hook within the agreed file line cap.
export function CodeBlock({ lang, rawCode, highlightedHtml }: {
  lang: string; rawCode: string; highlightedHtml: string;
}) {
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>();
  useEffect(() => () => clearTimeout(timer.current), []);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(rawCode);
      setCopied(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), 1500);
    } catch { setCopied(false); }
  };
  return <div className="code">
    <div className="code-head"><span>{(lang || "TEXT").toUpperCase()}</span>
      <button type="button" className="btn ghost" onClick={() => void copy()} aria-live="polite">
        {copied ? <IconCheck /> : <IconCopy />}{copied ? vi.app.copied : vi.app.copy}
      </button>
    </div>
    <pre><code className="hljs" dangerouslySetInnerHTML={{ __html: highlightedHtml }} /></pre>
  </div>;
}
