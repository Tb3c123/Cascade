import { Modal } from "../shared/Modal";

export interface ReviewDiffModalProps {
  open: boolean;
  changes: Array<{ status: string; path: string }>;
  diff: string;
  onClose: () => void;
}

export function ReviewDiffModal({ open, changes, diff, onClose }: ReviewDiffModalProps) {
  if (!open) return null;
  return (
    <Modal wide onClose={onClose} title={`Review thay đổi Git (${changes.length})`}>
      <div className="review-body">
        {changes.length === 0 ? (
          <p className="ov-empty">Working tree sạch — chưa có thay đổi chưa commit.</p>
        ) : (
          <>
            <ul className="review-list">
              {changes.map((c) => (
                <li key={c.path}>
                  <span className="ov-badge">{c.status || "M"}</span>
                  <code>{c.path}</code>
                </li>
              ))}
            </ul>
            {diff.trim() && <pre className="design-md-pre">{diff}</pre>}
          </>
        )}
      </div>
    </Modal>
  );
}
