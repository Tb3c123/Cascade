import { useCallback, useEffect, useRef, useState } from "react";
// biome-ignore format: compact
import { type StitchScreensResp, getStitchScreens, listStitchProjects, rawWorkspaceFileUrl, stitchAssetUrl, stitchFileUrl, stitchProjectId } from "../../api";
import { DesignSwatches } from "./DesignSwatches";
import { StitchLinker } from "../stitch/StitchLinker";

interface ScreenCard {
  id: string;
  title: string;
  kind: "html" | "image" | "remote";
  path?: string;
  html?: string;
  url?: string;
}

export interface DesignPaneProps {
  workspaceId?: string | null;
  running?: boolean;
  onInsertPrompt?: (text: string) => void;
}

function normalizeRemote(raw: unknown): ScreenCard[] {
  const arr = Array.isArray(raw) ? raw : (raw as { screens?: unknown[] } | null)?.screens;
  if (!Array.isArray(arr)) return [];
  return arr.map((s, i) => {
    const r = (s ?? {}) as Record<string, unknown>;
    const file = (v: unknown) => (typeof v === "string" ? v : (v as { downloadUrl?: string } | null)?.downloadUrl);
    const shotName = (r.screenshot as { name?: string } | null | undefined)?.name;
    return {
      id: String(r.name ?? r.id ?? `remote-${i}`),
      title: String(r.title ?? r.displayName ?? `Screen ${i + 1}`),
      kind: "remote",
      url: shotName ? stitchFileUrl(shotName) : (file(r.screenshot) ?? file(r.screenshotUrl) ?? file(r.url)),
    };
  });
}

// biome-ignore format: Keep DesignPane compact within line cap.
export function DesignPane({ workspaceId, running, onInsertPrompt }: DesignPaneProps) {
  const [tab, setTab] = useState<"screens" | "md">("screens");
  const [data, setData] = useState<StitchScreensResp | null>(null);
  const [projects, setProjects] = useState<Array<{ id: string; title: string }>>([]);
  const [active, setActive] = useState<ScreenCard | null>(null);
  const [mobile, setMobile] = useState(false);
  const [err, setErr] = useState("");
  const [loading, setLoading] = useState(true);
  const wasRunning = useRef(running);

  const load = useCallback(async () => {
    setLoading(true);
    setErr("");
    try {
      const res = await getStitchScreens(workspaceId);
      setData(res);
      if (res.configured) {
        const pr = await listStitchProjects().catch(() => null);
        const list = (pr?.projects as { projects?: Array<{ name?: string; id?: string; title?: string }> } | undefined)?.projects;
        if (Array.isArray(list)) setProjects(list.map((p) => ({ id: stitchProjectId(p.id ?? p.name ?? ""), title: p.title ?? stitchProjectId(p.name ?? "") })));
      }
    } catch { setErr("Không tải được dữ liệu Design / Stitch."); }
    finally { setLoading(false); }
  }, [workspaceId]);

  useEffect(() => { void load(); }, [load]);
  useEffect(() => {
    if (wasRunning.current && !running) void load();
    wasRunning.current = running;
  }, [running, load]);

  const screens: ScreenCard[] = [...normalizeRemote(data?.remote_screens), ...(data?.local_screens ?? [])];
  const sendToChat = (s: ScreenCard) => {
    onInsertPrompt?.(`Triển khai giao diện theo màn hình "${s.title}"${s.path ? ` (${s.path})` : ` (Stitch ID: ${s.id})`} và tuân thủ DESIGN.md của dự án.`);
  };

  return (
    <div className="rp-scroll">
      <div className="design-bar">
        <div className="design-tabs">
          <button type="button" className={tab === "screens" ? "btn sm primary" : "btn sm ghost"} onClick={() => { setTab("screens"); setActive(null); }}>
            Screens ({screens.length})
          </button>
          <button type="button" className={tab === "md" ? "btn sm primary" : "btn sm ghost"} onClick={() => setTab("md")}>DESIGN.md</button>
        </div>
        {workspaceId && data?.configured && <StitchLinker key={workspaceId} workspaceId={workspaceId} link={data.link} projects={projects} onLinked={load} onError={setErr} />}
      </div>
      {err && <p className="err">{err}</p>}
      {data?.remote_error && <p className="ov-empty">Stitch MCP: {data.remote_error}</p>}
      {tab === "md" ? <DesignSwatches markdown={data?.design_md} /> : active ? (
        <div className="design-preview">
          <div style={{ display: "flex", justifyContent: "space-between", gap: 8, flexWrap: "wrap" }}>
            <button type="button" className="btn sm ghost" onClick={() => setActive(null)}>← Danh sách</button>
            <div style={{ display: "flex", gap: 6 }}>
              <button type="button" className="btn sm" onClick={() => setMobile((m) => !m)}>{mobile ? "Desktop" : "Mobile"}</button>
              {onInsertPrompt && <button type="button" className="btn sm primary" onClick={() => sendToChat(active)}>Đưa vào chat</button>}
            </div>
          </div>
          {active.html ? (
            <iframe className={`design-frame${mobile ? " mobile" : ""}`} sandbox="allow-same-origin" title={active.title} srcDoc={active.html} />
          ) : (
            <img className="design-frame" style={{ objectFit: "contain" }} alt={active.title} src={active.path ? rawWorkspaceFileUrl(active.path, workspaceId) : stitchAssetUrl(active.url)} referrerPolicy="no-referrer" />
          )}
        </div>
      ) : loading ? (
        <p className="ov-empty">Đang tải màn hình Stitch…</p>
      ) : screens.length === 0 ? (
        <p className="ov-empty">Chưa có màn hình nào trong `.stitch/`, `docs/design/` hoặc Stitch Project. Nhập STITCH_API_KEY trong Cài đặt hoặc tạo `DESIGN.md`.</p>
      ) : (
        <div className="design-grid">
          {screens.map((s) => (
            <button key={s.id} type="button" className="design-card" onClick={() => setActive(s)}>
              {s.kind === "image" && s.path ? <img className="design-thumb" alt={s.title} src={rawWorkspaceFileUrl(s.path, workspaceId)} />
                : s.html ? <iframe className="design-thumb" sandbox="" title={s.title} srcDoc={s.html} />
                : s.url ? <img className="design-thumb" style={{ objectFit: "cover", objectPosition: "top" }} alt={s.title} src={stitchAssetUrl(s.url)} referrerPolicy="no-referrer" />
                : <div className="design-thumb" style={{ display: "grid", placeItems: "center", color: "#555" }}>Stitch Screen</div>}
              <strong>{s.title}</strong>
              <span className="design-id" title={s.path ?? s.id}>{s.kind === "remote" && s.id.length > 8 ? `…${s.id.slice(-8)}` : s.path ?? s.id}</span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
