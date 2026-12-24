import { useCallback, useEffect, useState } from "react";
import { type ShareItem, hoursLeft, listShares, revokeAllShares, revokeShare } from "../../api";
import "./shares.css";

const EMPTY = "Chưa có link chia sẻ nào đang hoạt động. Chỉ các báo cáo được bấm Chia sẻ trong chat mới xuất hiện tại đây.";
const NO_URL = "Link tạo trước 0.21.3 không lưu URL";

/** Tab Quản trị: xem, mở lại, chép và thu hồi mọi link chia sẻ báo cáo đang hoạt động. */
export function SharesPage() {
  const [items, setItems] = useState<ShareItem[] | null>(null);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);
  const [copiedId, setCopiedId] = useState("");
  const [err, setErr] = useState("");

  const run = useCallback(async (task: () => Promise<void>, fallback: string) => {
    setBusy(true);
    setErr("");
    try {
      await task();
    } catch (e) {
      setErr(e instanceof Error ? e.message : fallback);
    } finally {
      setBusy(false);
    }
  }, []);

  const load = useCallback(() => run(async () => setItems(await listShares()), "Không tải được danh sách link."), [run]);

  useEffect(() => {
    void load();
  }, [load]);

  const onRevoke = (id: string) => run(async () => {
    await revokeShare(id);
    setItems((prev) => prev?.filter((x) => x.id !== id) ?? null);
  }, "Không thu hồi được link.");

  const onRevokeAll = () => {
    if (!window.confirm("Thu hồi tất cả link chia sẻ? Người đang giữ link sẽ không xem được nữa.")) return;
    void run(async () => {
      await revokeAllShares();
      setItems([]);
    }, "Không thu hồi được các link.");
  };

  const onCopy = async (it: ShareItem) => {
    if (!it.url) return;
    try {
      const full = new URL(it.url, window.location.origin).href;
      await navigator.clipboard.writeText(full);
      setCopiedId(it.id);
      window.setTimeout(() => setCopiedId((cur) => (cur === it.id ? "" : cur)), 2000);
    } catch {
      setErr("Không sao chép được link vào clipboard.");
    }
  };

  const needle = query.trim().toLowerCase();
  const shown = items?.filter((x) => `${x.title}\n${x.source_path}`.toLowerCase().includes(needle)) ?? [];

  return (
    <div className="shr-page">
      <div className="shr-bar">
        <input type="search" className="shr-search" value={query} onChange={(e) => setQuery(e.target.value)} placeholder="Tìm theo tên báo cáo hoặc đường dẫn…" aria-label="Tìm link chia sẻ" />
        <button type="button" className="btn outline" disabled={busy} onClick={() => void load()}>Làm mới</button>
        <button type="button" className="btn danger" disabled={busy || !items?.length} onClick={onRevokeAll}>Thu hồi tất cả</button>
      </div>
      {err && <p className="err" role="alert">{err}</p>}
      {items === null && busy && <p className="empty">Đang tải…</p>}
      {items?.length === 0 && <p className="empty">{EMPTY}</p>}
      {!!items?.length && shown.length === 0 && <p className="empty">Không có link nào khớp từ khóa.</p>}
      <ul className="shr-list">
        {shown.map((it) => (
          <li key={it.id} className="shr-row">
            <div className="shr-info">
              <b>{it.title}</b> <span className="shr-badge">Còn ~{hoursLeft(it.expires_at)}g</span>
              <div className="shr-meta">Nguồn: <code>{it.source_path}</code> · ID: <code>{it.id}</code></div>
            </div>
            <div className="shr-actions">
              {it.url ? (
                <a className="btn outline pri" href={it.url} target="_blank" rel="noopener noreferrer" aria-label={`Mở xem ${it.title}`}>Mở xem</a>
              ) : (
                <button type="button" className="btn outline" disabled title={NO_URL}>Mở xem</button>
              )}
              <button type="button" className="btn outline" disabled={busy || !it.url} title={it.url ? undefined : NO_URL} aria-label={`Chép link ${it.title}`} onClick={() => void onCopy(it)}>
                {copiedId === it.id ? "Đã chép" : "Chép link"}
              </button>
              <button type="button" className="btn outline danger" disabled={busy} aria-label={`Thu hồi link ${it.title} (${it.id})`} onClick={() => void onRevoke(it.id)}>Thu hồi</button>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}
