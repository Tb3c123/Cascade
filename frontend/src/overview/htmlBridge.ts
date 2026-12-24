import { rawWorkspaceFileUrl } from "../api";

const EXTERNAL_RE = /^(?:https?:|data:|blob:|mailto:|javascript:|#)/i;
const IMG_SRC_RE = /(<img\b[^>]*?\bsrc=)(["'])([^"']+)\2/gi;

/** Chuẩn hóa đường dẫn nội bộ từ báo cáo HTML (`file://` hoặc tương đối). */
export function resolveReportRef(reportPath: string, rawHref: string): string | null {
  const trimmed = rawHref.trim();
  if (!trimmed || EXTERNAL_RE.test(trimmed)) return null;
  if (trimmed.startsWith("file://")) {
    return trimmed.replace(/^file:\/\//, "").split(/[?#]/)[0] || null;
  }
  const clean = trimmed.split(/[?#]/)[0];
  if (!clean) return null;
  if (clean.startsWith("/")) return clean;
  const base = reportPath.includes("/") ? reportPath.slice(0, reportPath.lastIndexOf("/")) : "";
  const parts = (base ? `${base}/${clean}` : clean).split("/");
  const stack: string[] = [];
  for (const seg of parts) {
    if (!seg || seg === ".") continue;
    if (seg === "..") {
      if (stack.length > 0 && stack[stack.length - 1] !== "..") stack.pop();
      else stack.push("..");
    } else {
      stack.push(seg);
    }
  }
  return stack.join("/");
}

/** Chèn bridge bắt click link/ảnh trong iframe báo cáo để mở ngay tại khung phải. */
export function injectLinkBridge(html: string): string {
  const bridge = `<script>(function(){document.addEventListener("click",function(e){var t=e.target;if(!t||!t.closest)return;var a=t.closest("a[href]");if(a){var h=a.getAttribute("href")||"";if(h&&!/^(?:https?:|mailto:|javascript:|#)/i.test(h)){e.preventDefault();window.parent.postMessage({type:"cascade-open",href:h},"*");}return;}var im=t.closest("img[data-cascade-ref]");if(im){e.preventDefault();window.parent.postMessage({type:"cascade-open",href:im.getAttribute("data-cascade-ref")},"*");}});})();</script>`;
  return /<\/body>/i.test(html) ? html.replace(/<\/body>/i, `${bridge}</body>`) : `${html}${bridge}`;
}

/** Nạp ảnh nội bộ trong HTML sang blob URL bằng phiên đăng nhập hiện tại. */
export async function inlineReportAssets(
  html: string,
  reportPath: string,
  workspaceId?: string | null,
): Promise<{ html: string; revoke: () => void }> {
  const refs = new Map<string, string>();
  for (const m of html.matchAll(IMG_SRC_RE)) {
    const raw = m[3];
    const resolved = resolveReportRef(reportPath, raw);
    if (resolved && !refs.has(raw)) refs.set(raw, resolved);
  }
  const blobs = new Map<string, string>();
  const created: string[] = [];
  await Promise.all(
    [...refs.entries()].map(async ([raw, resolved]) => {
      try {
        const res = await fetch(rawWorkspaceFileUrl(resolved, workspaceId), { credentials: "same-origin" });
        if (!res.ok) return;
        const url = URL.createObjectURL(await res.blob());
        created.push(url);
        blobs.set(raw, url);
      } catch {
        // Giữ nguyên src gốc nếu không tải được ảnh nội bộ.
      }
    }),
  );
  const out = html.replace(IMG_SRC_RE, (full, pre, q, src) => {
    const blob = blobs.get(src);
    const resolved = refs.get(src);
    return blob && resolved ? `${pre}${q}${blob}${q} data-cascade-ref=${q}${resolved}${q}` : full;
  });
  return { html: injectLinkBridge(out), revoke: () => created.forEach((u) => URL.revokeObjectURL(u)) };
}
