import { useState } from "react";
import type { WorkspaceInfo } from "../api";
import { Modal } from "../shared/Modal";
import { vi } from "../shared/vi";

export function CreateProjectModal({
  onClose,
  onCreate,
}: {
  onClose: () => void;
  onCreate: (name: string) => Promise<void>;
}) {
  const [name, setName] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const submit = async () => {
    const trimmed = name.trim();
    if (!trimmed || busy) return;
    setBusy(true);
    setErr("");
    try {
      await onCreate(trimmed);
      onClose();
    } catch (e) {
      setErr(e instanceof Error && e.message ? e.message : vi.errors.generic);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal title={vi.sidebar.newProject} onClose={onClose}>
      <label className="field">
        {vi.sidebar.projectName}
        <input
          value={name}
          placeholder="my-project"
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") void submit();
          }}
        />
      </label>
      {err && <p style={{ color: "var(--danger)", fontSize: 13 }}>{err}</p>}
      <button
        type="button"
        className="btn primary"
        style={{ width: "100%", height: 38 }}
        aria-busy={busy}
        disabled={busy || !name.trim()}
        onClick={() => void submit()}
      >
        {vi.sidebar.createProject}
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
  const [deleteFiles, setDeleteFiles] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const submit = async () => {
    if (busy) return;
    setBusy(true);
    setErr("");
    try {
      await onDelete(workspace.id, deleteFiles);
      onClose();
    } catch (e) {
      setErr(e instanceof Error && e.message ? e.message : vi.errors.generic);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal title={`${vi.sidebar.deleteProject}: ${workspace.name}`} onClose={onClose}>
      <p>{vi.sidebar.deleteProjectConfirm}</p>
      <label className="field" style={{ flexDirection: "row", alignItems: "center" }}>
        <input type="checkbox" checked={deleteFiles} onChange={(e) => setDeleteFiles(e.target.checked)} />
        {vi.sidebar.deleteProjectFiles}
      </label>
      {err && <p style={{ color: "var(--danger)", fontSize: 13 }}>{err}</p>}
      <button
        type="button"
        className="btn danger"
        style={{ width: "100%", height: 38 }}
        aria-busy={busy}
        disabled={busy}
        onClick={() => void submit()}
      >
        {vi.app.delete}
      </button>
    </Modal>
  );
}
