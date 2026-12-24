import { useEffect, useState } from "react";
import { type ShareItem, createShare, listShares, revokeShare } from "../../api";
import { inlineReportAssets } from "../htmlBridge";

interface Props {
  title: string;
  sourcePath: string;
  rawHtml: string;
  workspaceId?: string | null;
}

export function ShareBar({ title, sourcePath, rawHtml, workspaceId }: Props) {
  const [items, setItems] = useState<ShareItem[]>([]);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  const [err, setErr] = useState("");

  useEffect(() => {
    void listShares(sourcePath).then(setItems).catch(() => {});
  }, [sourcePath]);

  const packHtml = async () => (await inlineReportAssets(rawHtml, sourcePath, workspaceId, false)).html;

  const onCreate = async () => {
    setBusy(true);
    setErr("");
    setNote("");
    try {
      const packed = await packHtml();
      const { item, url } = await createShare(title, sourcePath, packed);
      setItems((prev) => [item, ...prev]);
      const full = `${window.location.origin}${url}`;
      await navigator.clipboard?.writeText(full).catch(() => {});
      setNote(`Đã tạo & chép link 48h: ${full}`);
    } catch (e) {
      setErr(e instanceof Error ? e.message : "Không tạo được link chia sẻ.");
    } finally {
      setBusy(false);
    }
  };

  const onDownload = async () => {
    setBusy(true);
    setErr("");
    try {
      const packed = await packHtml();
      const blob = new Blob([packed], { type: "text/html;charset=utf-8" });
      const href = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = href;
      a.download = sourcePath.split("/").pop() || "report.html";
      a.click();
      setTimeout(() => URL.revokeObjectURL(href), 1000);
    } catch (e) {
      setErr(e instanceof Error ? e.message : "Không tải được tệp.");
    } finally {
      setBusy(false);
    }
  };

  const onRevoke = async (id: string) => {
    await revokeShare(id).catch(() => {});
    setItems((prev) => prev.filter((x) => x.id !== id));
  };

  const hoursLeft = (exp: number) => Math.max(1, Math.ceil((exp * 1000 - Date.now()) / 3600000));

  return (
    <div style={{ padding: "8px 10px", borderBottom: "1px solid var(--border)", background: "var(--panel)", display: "grid", gap: 6, fontSize: "var(--fs-xs)" }}>
      <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
        <button type="button" className="btn sm primary" disabled={busy} onClick={() => void onCreate()}>
          {busy ? "Đang đóng gói…" : "Tạo link 48h (0 mật khẩu)"}
        </button>
        <button type="button" className="btn sm ghost" disabled={busy} onClick={() => void onDownload()}>
          Tải .html tự chứa
        </button>
        <span style={{ color: "var(--text-dim)" }}>Tự hủy sau 48h · Chống spam 20 lượt/phút/IP</span>
      </div>
      {note && <code style={{ wordBreak: "break-all", color: "var(--accent)" }}>{note}</code>}
      {err && <span className="err">{err}</span>}
      {items.length > 0 && (
        <div style={{ display: "grid", gap: 4 }}>
          {items.map((it) => (
            <div key={it.id} style={{ display: "flex", gap: 8, alignItems: "center", justifyContent: "space-between" }}>
              <span>Link <code>{it.id}</code> · còn ~{hoursLeft(it.expires_at)}g</span>
              <button type="button" className="btn sm ghost" onClick={() => void onRevoke(it.id)}>Thu hồi</button>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
