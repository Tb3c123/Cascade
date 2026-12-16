import { useEffect, useState } from "react";
import { type ConversationPreview, getPreview } from "../api/storage";
import { cliLabel } from "../shared/format";
import type { CliName } from "../api/types";
import { vi } from "../shared/vi";

export function Preview({ cli, nativeId }: { cli: CliName; nativeId: string }) {
  const [data, setData] = useState<ConversationPreview | null>(null);
  const [failed, setFailed] = useState(false);
  const s = vi.storage;

  useEffect(() => {
    let alive = true;
    getPreview(cli, nativeId).then((d) => alive && setData(d), () => alive && setFailed(true));
    return () => { alive = false; };
  }, [cli, nativeId]);

  if (failed) return <div className="st-preview">{s.failed}</div>;
  if (!data) return <div className="st-preview">{vi.app.loading}</div>;
  return (
    <div className="st-preview">
      {data.messages.length === 0 && <p>{s.noContent}</p>}
      {data.messages.map((m, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: danh sách tĩnh, không sắp xếp lại.
        <div key={i}>
          <p><b>{m.role === "user" ? s.you : cliLabel(cli)}</b>{m.text}</p>
        </div>
      ))}
    </div>
  );
}
