import type { GitTargetInput } from "../api/roomV2";
import { modeFromSteps, pushModeLabel, stepsFromMode } from "./gitModes";

interface Props {
  value: GitTargetInput;
  onChange: (next: GitTargetInput) => void;
  readOnly: boolean;
  repoRequired?: boolean;
  warnEmptyRepo?: boolean;
}

/** Kho Git, nhánh gốc và các bước sau khi làm xong; Member chỉ thấy dạng chữ. */
export function GitFields({ value, onChange, readOnly, repoRequired, warnEmptyRepo }: Props) {
  const { git_repo_url: url, git_base_branch: base, git_push_mode: mode } = value;
  const { push, pr } = stepsFromMode(mode);
  const set = (patch: Partial<GitTargetInput>) => onChange({ ...value, ...patch });
  const warning = warnEmptyRepo && mode !== "local" && !url.trim() && (
    <p role="status" className="tm-warn">Chưa có kho Git: máy chỉ commit cục bộ.</p>
  );

  if (readOnly) {
    return (
      <>
        <dl className="tm-gitview">
          <dt>Kho Git (URL)</dt>
          <dd>{url ? <code>{url}</code> : "Chưa cấu hình"}</dd>
          <dt>Nhánh gốc</dt>
          <dd><code>{base || "main"}</code></dd>
          <dt>Sau khi làm xong</dt>
          <dd>{pushModeLabel(mode)}</dd>
        </dl>
        {warning}
      </>
    );
  }
  return (
    <>
      <div className="tm-gitgrid">
        <label className="tm-field">
          <span>Kho Git (URL){mode === "local" && <em> (không bắt buộc)</em>}</span>
          <input value={url} required={repoRequired} maxLength={500} placeholder="https://github.com/to-chuc/du-an.git" onChange={(e) => set({ git_repo_url: e.target.value })} />
        </label>
        <label className="tm-field">
          <span>Nhánh gốc</span>
          <input value={base} maxLength={100} placeholder="main" onChange={(e) => set({ git_base_branch: e.target.value })} />
        </label>
      </div>
      <fieldset className="tm-steps">
        <legend>Sau khi làm xong</legend>
        <label>
          <input type="checkbox" checked disabled readOnly />
          Lưu commit trên máy
        </label>
        <label>
          <input type="checkbox" checked={push} onChange={(e) => set({ git_push_mode: modeFromSteps(e.target.checked, e.target.checked && pr) })} />
          Đẩy nhánh riêng (push)
        </label>
        <label>
          <input type="checkbox" checked={pr} onChange={(e) => set({ git_push_mode: modeFromSteps(push, e.target.checked) })} />
          Tạo Pull Request (PR)
        </label>
      </fieldset>
      {warning}
    </>
  );
}
