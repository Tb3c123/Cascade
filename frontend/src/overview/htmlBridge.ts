import { rawWorkspaceFileUrl } from "../api";

const EXTERNAL_RE = /^(?:https?:|data:|blob:|mailto:|javascript:|#)/i;
const IMG_SRC_RE = /(<img\b[^>]*?\bsrc=)(["'])([^"']+)\2/gi;
const MAX_CACHE = 24;
const ASSET_CACHE = new Map<string, string>();

function cacheGet(key: string): string | undefined {
  const val = ASSET_CACHE.get(key);
  if (val !== undefined) {
    ASSET_CACHE.delete(key);
    ASSET_CACHE.set(key, val);
  }
  return val;
}

function cacheSet(key: string, val: string): void {
  if (ASSET_CACHE.has(key)) ASSET_CACHE.delete(key);
  else if (ASSET_CACHE.size >= MAX_CACHE) {
    const first = ASSET_CACHE.keys().next().value;
    if (first !== undefined) ASSET_CACHE.delete(first);
  }
  ASSET_CACHE.set(key, val);
}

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
  const abs = base.startsWith("/");
  const parts = (base ? `${base}/${clean}` : clean).split("/");
  const stack: string[] = [];
  for (const seg of parts) {
    if (!seg || seg === ".") continue;
    if (seg === "..") {
      if (stack.length > 0 && stack[stack.length - 1] !== "..") stack.pop();
      else if (!abs) stack.push("..");
    } else {
      stack.push(seg);
    }
  }
  return `${abs ? "/" : ""}${stack.join("/")}`;
}

/** Chèn bridge bắt click link/ảnh trong iframe báo cáo để mở ngay tại khung phải. */
export function injectLinkBridge(html: string): string {
  const bridge = `<script>(function(){document.addEventListener("click",function(e){var t=e.target;if(!t||!t.closest)return;var a=t.closest("a[href]");if(a){var h=a.getAttribute("href")||"";if(h&&!/^(?:https?:|mailto:|javascript:|#)/i.test(h)){e.preventDefault();window.parent.postMessage({type:"cascade-open",href:h},"*");}return;}var im=t.closest("img[data-cascade-ref]");if(im){e.preventDefault();window.parent.postMessage({type:"cascade-open",href:im.getAttribute("data-cascade-ref"),resolved:true},"*");}});})();</script>`;
  return /<\/body>/i.test(html) ? html.replace(/<\/body>/i, `${bridge}</body>`) : `${html}${bridge}`;
}

function blobToDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result ?? ""));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

/** Kiểm tra HTML có chứa ảnh nội bộ cần nạp không. */
export function hasLocalReportAssets(html: string, reportPath: string): boolean {
  for (const m of html.matchAll(IMG_SRC_RE)) {
    if (resolveReportRef(reportPath, m[3])) return true;
  }
  return false;
}

/** Nạp ảnh nội bộ trong HTML sang data URL (có cache RAM 24 ảnh, tương thích Safari/sandbox). */
export async function inlineReportAssets(
  html: string,
  reportPath: string,
  workspaceId?: string | null,
  bridge = true,
): Promise<{ html: string; revoke: () => void }> {
  const refs = new Map<string, string>();
  for (const m of html.matchAll(IMG_SRC_RE)) {
    const raw = m[3];
    const resolved = resolveReportRef(reportPath, raw);
    if (resolved && !refs.has(raw)) refs.set(raw, resolved);
  }
  if (refs.size === 0) return { html: bridge ? injectLinkBridge(html) : html, revoke: () => {} };
  const dataUrls = new Map<string, string>();
  await Promise.all(
    [...refs.entries()].map(async ([raw, resolved]) => {
      const key = `${workspaceId ?? ""}::${resolved}`;
      const hit = cacheGet(key);
      if (hit) { dataUrls.set(raw, hit); return; }
      try {
        const res = await fetch(rawWorkspaceFileUrl(resolved, workspaceId), { credentials: "same-origin" });
        if (!res.ok) return;
        const url = await blobToDataUrl(await res.blob());
        if (url) { cacheSet(key, url); dataUrls.set(raw, url); }
      } catch {
        // Giữ nguyên src gốc nếu không tải được ảnh nội bộ.
      }
    }),
  );
  const out = html.replace(IMG_SRC_RE, (full, pre, q, src) => {
    const url = dataUrls.get(src);
    const resolved = refs.get(src);
    return url && resolved ? `${pre}${q}${url}${q} data-cascade-ref=${q}${resolved}${q}` : full;
  });
  return { html: bridge ? injectLinkBridge(out) : out, revoke: () => {} };
}
