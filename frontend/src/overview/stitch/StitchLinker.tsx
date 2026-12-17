import { useState } from "react";
import { type StitchLink, linkStitchProject, stitchProjectId } from "../../api";
import { useBusy } from "../../shared/busy/useBusy";
import { vi } from "../../shared/vi";
import { stitchVi } from "./text";

export interface StitchLinkerProps {
  workspaceId: string;
  link?: StitchLink | null;
  projects: Array<{ id: string; title: string }>;
  onLinked: () => Promise<void>;
  onError: (message: string) => void;
}

const SITE = "https://stitch.withgoogle.com/";
const projectUrl = (id: string) => (id ? `${SITE}projects/${id}` : "");

/** Hiện dự án Stitch đang gắn; chọn dự án khác là gắn ngay, không cần nút xác nhận. */
export function StitchLinker({ workspaceId, link, projects, onLinked, onError }: StitchLinkerProps) {
  const [changing, setChanging] = useState(false);
  const [typed, setTyped] = useState("");
  const [busy, run] = useBusy();
  const id = stitchProjectId(link?.stitch_project_id ?? "");
  const how = stitchVi.source[link?.source as keyof typeof stitchVi.source];

  const choose = (raw: string) =>
    void run("link", async () => {
      const next = stitchProjectId(raw);
      try {
        await linkStitchProject(workspaceId, next, projectUrl(next));
        setChanging(false);
        await onLinked();
      } catch {
        onError(stitchVi.linkFailed);
      }
    });

  return (
    <div className="stitch-link" aria-busy={!!busy}>
      {id && !changing ? (
        <>
          <span className="stitch-name" title={id}>
            {projects.find((p) => p.id === id)?.title || id}
          </span>
          {how && <span className="ov-badge">{how}</span>}
          <button type="button" className="btn sm ghost" onClick={() => setChanging(true)}>
            {stitchVi.change}
          </button>
        </>
      ) : projects.length > 0 ? (
        <select
          className="ctl"
          aria-label={stitchVi.pick}
          value={id}
          disabled={!!busy}
          onChange={(e) => choose(e.target.value)}
        >
          <option value="">{id ? stitchVi.unlink : stitchVi.pick}</option>
          {projects.map((p) => (
            <option key={p.id} value={p.id}>
              {p.title || p.id}
            </option>
          ))}
        </select>
      ) : (
        <input
          className="ctl"
          placeholder={stitchVi.typeId}
          aria-label={stitchVi.typeId}
          value={typed}
          disabled={!!busy}
          onChange={(e) => setTyped(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && typed.trim() && choose(typed)}
        />
      )}
      {changing && (
        <button type="button" className="btn sm ghost" onClick={() => setChanging(false)}>
          {vi.app.cancel}
        </button>
      )}
      <a className="btn sm ghost" href={projectUrl(id) || SITE} target="_blank" rel="noreferrer">
        Stitch ↗
      </a>
    </div>
  );
}
