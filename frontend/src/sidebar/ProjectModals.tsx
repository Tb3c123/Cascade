import { useState } from "react";
import type { CreateWorkspaceInput, WorkspaceInfo } from "../api";
import { Modal } from "../shared/Modal";
import { vi } from "../shared/vi";

async function pickNativeFolder(): Promise<string | null> {
  const tauri = (window as { __TAURI_INTERNALS__?: { invoke: (cmd: string) => Promise<string | null> } }).__TAURI_INTERNALS__;
  if (!tauri?.invoke) return null;
  try {
    return await tauri.invoke("pick_folder");
  } catch {
    return null;
  }
}

export function CreateProjectModal({
  onClose,
  onCreate,
}: {
  onClose: () => void;
  onCreate: (input: CreateWorkspaceInput) => Promise<void>;
}) {
  const [mode, setMode] = useState<"create" | "link">("create");
  const [name, setName] = useState("");
  const [path, setPath] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const hasTauri = Boolean((window as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__);

  const pick = async () => {
    const picked = await pickNativeFolder();
    if (!picked) return;
    setPath(picked);
    if (!name.trim() && mode === "link") {
      const seg = picked.replace(/[\\/]+$/, "").split(/[\\/]/).pop();
      if (seg) setName(seg);
    }
  };

  const canSubmit = mode === "create" ? Boolean(name.trim()) : Boolean(path.trim());
  const submit = async () => {
    if (!canSubmit || busy) return;
    setBusy(true);
    setErr("");
    try {
      await onCreate({ mode, name: name.trim() || undefined, path: path.trim() || undefined });
      onClose();
    } catch (e) {
      setErr(e instanceof Error && e.message ? e.message : vi.errors.generic);
    } finally {
      setBusy(false);
    }
  };

  return (
    <Modal title={vi.sidebar.newProject} onClose={onClose}>
      <div className="seg" style={{ display: "flex", gap: 6, marginBottom: 10 }}>
        <button type="button" className={`btn ${mode === "create" ? "primary" : "ghost"}`} style={{ flex: 1 }} onClick={() => setMode("create")}>{vi.sidebar.createProject}</button>
        <button type="button" className={`btn ${mode === "link" ? "primary" : "ghost"}`} style={{ flex: 1 }} onClick={() => setMode("link")}>{vi.sidebar.linkFolder}</button>
      </div>
      <label className="field">
        {vi.sidebar.projectName}
        <input
          value={name}
          placeholder={mode === "link" ? "Để trống sẽ lấy theo tên thư mục" : "my-project"}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => { if (e.key === "Enter") void submit(); }}
        />
      </label>
      <label className="field">
        {mode === "link" ? vi.sidebar.folderPath : vi.sidebar.parentFolderOpt}
        <div style={{ display: "flex", gap: 6 }}>
          <input
            style={{ flex: 1 }}
            value={path}
            placeholder={mode === "link" ? "/path/to/folder hoặc D:\\Projects\\app" : "Mặc định: thư mục Workspace"}
            onChange={(e) => setPath(e.target.value)}
            onKeyDown={(e) => { if (e.key === "Enter") void submit(); }}
          />
          {hasTauri && (
            <button type="button" className="btn ghost" onClick={() => void pick()}>
              {vi.sidebar.pickFolder}
            </button>
          )}
        </div>
      </label>
      {err && <p style={{ color: "var(--danger)", fontSize: 13 }}>{err}</p>}
      <button
        type="button"
        className="btn primary"
        style={{ width: "100%", height: 38 }}
        aria-busy={busy}
        disabled={busy || !canSubmit}
        onClick={() => void submit()}
      >
        {mode === "link" ? vi.sidebar.linkFolder : vi.sidebar.createProject}
      </button>
    </Modal>
  );
}

export function DeleteProjectModal({
  workspace,
  onClose,
  onDelete,
}: {
  workspace: WorkspaceInfo;
  onClose: () => void;
  onDelete: (id: string, deleteFiles: boolean) => Promise<void>;
}) {
  const isLinked = workspace.kind === "linked";
  const [deleteFiles, setDeleteFiles] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const submit = async () => {
    if (busy) return;
    setBusy(true);
    setErr("");
    try {
      await onDelete(workspace.id, isLinked ? false : deleteFiles);
      onClose();
    } catch (e) {
      setErr(e instanceof Error && e.message ? e.message : vi.errors.generic);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal title={`${isLinked ? vi.sidebar.unlinkProject : vi.sidebar.deleteProject}: ${workspace.name}`} onClose={onClose}>
      <p>{isLinked ? vi.sidebar.unlinkHint : vi.sidebar.deleteProjectConfirm}</p>
      {!isLinked && (
        <label className="field" style={{ flexDirection: "row", alignItems: "center" }}>
          <input type="checkbox" checked={deleteFiles} onChange={(e) => setDeleteFiles(e.target.checked)} />
          {vi.sidebar.deleteProjectFiles}
        </label>
      )}
      {err && <p style={{ color: "var(--danger)", fontSize: 13 }}>{err}</p>}
      <button
        type="button"
        className="btn danger"
        style={{ width: "100%", height: 38 }}
        aria-busy={busy}
        disabled={busy}
        onClick={() => void submit()}
      >
        {isLinked ? vi.sidebar.unlinkProject : vi.app.delete}
      </button>
    </Modal>
  );
}
