export interface ReviewPaneProps {
  changes: Array<{ status: string; path: string }>;
  diff: string;
}

export function ReviewPane({ changes, diff }: ReviewPaneProps) {
  return (
    <div className="rp-scroll">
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
    </div>
  );
}
