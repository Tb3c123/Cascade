import { useMemo } from "react";

const COLOR_RE = /(#[0-9a-fA-F]{6}\b|#[0-9a-fA-F]{3}\b|oklch\([^)]+\))/g;

export function DesignSwatches({ markdown }: { markdown?: string | null }) {
  const colors = useMemo(() => {
    if (!markdown) return [];
    const seen = new Set<string>();
    for (const m of markdown.matchAll(COLOR_RE)) {
      seen.add(m[1]);
      if (seen.size >= 16) break;
    }
    return [...seen];
  }, [markdown]);

  if (!markdown?.trim()) {
    return <p className="ov-empty">Chưa có tệp DESIGN.md trong thư mục project này.</p>;
  }

  return (
    <div className="design-md-wrap">
      {colors.length > 0 && (
        <div className="swatch-grid" aria-label="Bảng màu trích xuất từ DESIGN.md">
          {colors.map((c) => (
            <div key={c} className="swatch-item">
              <span className="swatch-dot" style={{ background: c }} />
              <code>{c}</code>
            </div>
          ))}
        </div>
      )}
      <pre className="design-md-pre">{markdown}</pre>
    </div>
  );
}
