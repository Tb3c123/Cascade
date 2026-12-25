import { useState } from "react";
import { roomApi } from "../../api/roomIssues";
import type { RoomTarget } from "../../api/rooms";
import { Modal } from "../../shared/Modal";
import { safeLink } from "../roomEvents";
import { useAction } from "../useAction";

/** Mở Artifact HTML. Phòng máy khác cần Bearer nên xem trong khung cô lập (không cùng origin). */
export function ArtifactLink({ room, artId, reportUrl }: { room: RoomTarget; artId: string; reportUrl: string }) {
  const [html, setHtml] = useState<string | null>(null);
  const { busy, error, run } = useAction();
  const base = room.hostUrl || location.origin;
  if (!artId || !room.token) {
    const href = artId ? roomApi.artifactPath(room, artId) : safeLink(reportUrl, base);
    return href ? <a className="btn tm-outline" href={href} target="_blank" rel="noopener noreferrer">Mở Artifact HTML</a> : null;
  }
  return <>
    <button type="button" className="btn tm-outline" disabled={busy} onClick={() => void run(async () => setHtml(await roomApi.artifactHtml(room, artId)))}>
      {busy ? "Đang tải…" : "Mở Artifact HTML"}
    </button>
    {error && <span role="alert" className="tm-error">{error}</span>}
    {html !== null && (
      <Modal title="Artifact HTML" wide onClose={() => setHtml(null)}>
        <iframe className="tm-artifact" title="Artifact HTML" sandbox="allow-scripts" srcDoc={html} />
        <button type="button" className="btn ghost" onClick={() => setHtml(null)}>Đóng</button>
      </Modal>
    )}
  </>;
}
