import { useState } from "react";
import type { RunChoice, RunMode } from "../api/roomV2";
import type { CliPref, WorkspaceInfo } from "../api/types";
import { defaultChoice } from "./pingModel";

const CLIS: [CliPref, string][] = [["auto", "Tự động (auto)"], ["agy", "agy"], ["claude", "claude"], ["codex", "codex"]];
const MODES: RunMode[] = ["edit", "plan", "auto"];

interface Props {
  workspaces: WorkspaceInfo[]; workspaceId?: string | null; label: string; busy: boolean;
  /** Máy Peer bắt buộc chọn Project; Host để trống thì dùng Project của phòng. */
  required: boolean;
  onRun: (choice: RunChoice) => void;
}

/** Chọn nhanh Project cục bộ, CLI (mặc định auto) và chế độ rồi chạy trên máy này. */
export function RunPicker({ workspaces, workspaceId, label, busy, required, onRun }: Props) {
  const [choice, setChoice] = useState<RunChoice>(() => defaultChoice(workspaceId));
  const set = (patch: Partial<RunChoice>) => setChoice((c) => ({ ...c, ...patch }));
  const chosen = workspaces.some((w) => w.id === choice.workspace_id) ? choice.workspace_id : "";
  return (
    <div className="tm-run">
      <div className="tm-props">
        <label>Project cục bộ
          <select value={chosen} onChange={(e) => set({ workspace_id: e.target.value })}>
            <option value="">{required ? "Chọn Project…" : "Project của phòng"}</option>
            {workspaces.map((w) => <option key={w.id} value={w.id}>{w.name}</option>)}
          </select>
        </label>
        <label>CLI
          <select value={choice.cli} onChange={(e) => set({ cli: e.target.value as CliPref })}>
            {CLIS.map(([k, l]) => <option key={k} value={k}>{l}</option>)}
          </select>
        </label>
        <label>Chế độ
          <select value={choice.execution_mode} onChange={(e) => set({ execution_mode: e.target.value as RunMode })}>
            {MODES.map((m) => <option key={m} value={m}>{m}</option>)}
          </select>
        </label>
      </div>
      {choice.execution_mode === "auto"
        ? <p className="tm-warn">Auto cho phép chạy lệnh trên máy này theo nội dung do máy khác gửi. Hãy đọc kỹ trước khi chạy.</p>
        : <p className="tm-muted">Cần tự commit và push thì có thể phải chọn chế độ auto.</p>}
      <button type="button" className="btn primary" disabled={busy || (required && !chosen)}
        onClick={() => onRun({ ...choice, workspace_id: chosen })}>{label}</button>
    </div>
  );
}
