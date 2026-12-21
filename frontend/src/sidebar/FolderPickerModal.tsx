import { useEffect, useState } from "react";
import { type WorkspaceInfo, browseDirs, createDir } from "../api";
import { IconFolder } from "../shared/icons";
import { Modal } from "../shared/Modal";
import { vi } from "../shared/vi";

export async function pickNativeFolder(): Promise<string | null> {
  const tauri = (window as { __TAURI_INTERNALS__?: { invoke: (cmd: string) => Promise<string | null> } }).__TAURI_INTERNALS__;
  if (!tauri?.invoke) return null;
  try { return await tauri.invoke("pick_folder"); } catch { return null; }
}

export function FolderPickerModal({ initialPath, onClose, onPick }: {
  initialPath?: string; onClose: () => void; onPick: (path: string) => void;
}) {
  const [current, setCurrent] = useState(initialPath ?? "");
  const [parent, setParent] = useState<string | null>(null);
  const [dirs, setDirs] = useState<{ name: string; path: string }[]>([]);
  const [newName, setNewName] = useState("");
  const [err, setErr] = useState("");
  const [loading, setLoading] = useState(false);

  const load = async (target?: string) => {
    setLoading(true);
    setErr("");
    try {
      const res = await browseDirs(target);
      setCurrent(res.current); setParent(res.parent); setDirs(res.dirs);
    } catch (e) {
      setErr(e instanceof Error && e.message ? e.message : vi.errors.generic);
    } finally { setLoading(false); }
  };

  useEffect(() => { void load(initialPath || undefined); }, [initialPath]);

  const mkdir = async () => {
    const trimmed = newName.trim();
    if (!trimmed || !current.trim() || loading) return;
    setLoading(true); setErr("");
    try {
      const res = await createDir(current.trim(), trimmed);
      setNewName("");
      await load(res.path);
    } catch (e) { setErr(e instanceof Error && e.message ? e.message : vi.errors.generic); setLoading(false); }
  };

  return (
    <Modal title={vi.sidebar.pickFolder} onClose={onClose}>
      <div style={{ display: "flex", gap: 6, marginBottom: 8 }}>
        <input style={{ flex: 1 }} value={current} onChange={(e) => setCurrent(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") void load(current); }} />
        <button type="button" className="btn ghost" disabled={!parent || loading} onClick={() => parent && void load(parent)}>
          {vi.sidebar.upDir}
        </button>
        <button type="button" className="btn ghost" disabled={loading} onClick={() => void load(current)}>Mở</button>
      </div>
      {err && <p style={{ color: "var(--danger)", fontSize: 13 }}>{err}</p>}
      <div style={{ maxHeight: 280, overflowY: "auto", border: "1px solid var(--border)", borderRadius: 8, padding: 4, marginBottom: 10 }}>
        {loading && <div className="empty">Đang tải…</div>}
        {!loading && dirs.length === 0 && <div className="empty">{vi.sidebar.emptyDirs}</div>}
        {!loading && dirs.map((d) => (
          <button key={d.path} type="button" className="thread" style={{ width: "100%", justifyContent: "flex-start" }} onClick={() => void load(d.path)}>
            <IconFolder /><span>{d.name}</span>
          </button>
        ))}
      </div>
      <div style={{ display: "flex", gap: 6, marginBottom: 10 }}>
        <input style={{ flex: 1 }} value={newName} placeholder="Tên thư mục con mới…"
          onChange={(e) => setNewName(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") void mkdir(); }} />
        <button type="button" className="btn ghost" disabled={loading || !newName.trim()} onClick={() => void mkdir()}>+ Tạo thư mục</button>
      </div>
      <button type="button" className="btn primary" style={{ width: "100%", height: 38 }} disabled={!current.trim()}
        onClick={() => { onPick(current.trim()); onClose(); }}>
        {vi.sidebar.pickThisFolder}
      </button>
    </Modal>
  );
}

export function LinkFolderModal({ workspace, onClose, onSave }: {
  workspace: WorkspaceInfo; onClose: () => void;
  onSave: (id: string, path: string, name?: string) => Promise<void>;
}) {
  const [path, setPath] = useState(workspace.dir);
  const [name, setName] = useState(workspace.name);
  const [browsing, setBrowsing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");

  const pick = async () => {
    const picked = await pickNativeFolder();
    if (picked) setPath(picked);
    else setBrowsing(true);
  };
  const submit = async () => {
    if (!path.trim() || busy) return;
    setBusy(true); setErr("");
    try { await onSave(workspace.id, path.trim(), name.trim() || undefined); onClose(); }
    catch (e) { setErr(e instanceof Error && e.message ? e.message : vi.errors.generic); }
    finally { setBusy(false); }
  };

  return (
    <>
      <Modal title={`${vi.sidebar.editFolder}: ${workspace.name}`} onClose={onClose}>
        <label className="field">
          {vi.sidebar.projectName}
          <input value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label className="field">
          {vi.sidebar.folderPath}
          <div style={{ display: "flex", gap: 6 }}>
            <input style={{ flex: 1 }} value={path} onChange={(e) => setPath(e.target.value)}
              onKeyDown={(e) => { if (e.key === "Enter") void submit(); }} />
            <button type="button" className="btn ghost" onClick={() => void pick()}>{vi.sidebar.pickFolder}</button>
          </div>
        </label>
        {err && <p style={{ color: "var(--danger)", fontSize: 13 }}>{err}</p>}
        <button type="button" className="btn primary" style={{ width: "100%", height: 38 }} aria-busy={busy}
          disabled={busy || !path.trim()} onClick={() => void submit()}>
          {vi.sidebar.saveFolder}
        </button>
      </Modal>
      {browsing && <FolderPickerModal initialPath={path} onClose={() => setBrowsing(false)} onPick={setPath} />}
    </>
  );
}
