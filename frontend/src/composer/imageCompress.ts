const MAX_EDGE = 1920;
const MIN_COMPRESS_BYTES = 300 * 1024;
const SKIP_TYPES = new Set(["image/gif", "image/svg+xml"]);

/** Tính kích thước mới giữ tỷ lệ khi cạnh lớn hơn `maxEdge`. */
export function fitSize(w: number, h: number, maxEdge = MAX_EDGE): { width: number; height: number } {
  if (w <= 0 || h <= 0) return { width: w, height: h };
  const top = Math.max(w, h);
  if (top <= maxEdge) return { width: w, height: h };
  const ratio = maxEdge / top;
  return { width: Math.max(1, Math.round(w * ratio)), height: Math.max(1, Math.round(h * ratio)) };
}

function toBlob(canvas: HTMLCanvasElement, mime: string, quality: number): Promise<Blob | null> {
  return new Promise((resolve) => canvas.toBlob(resolve, mime, quality));
}

function renameExt(name: string, ext: string): string {
  return /\.[a-z0-9]+$/i.test(name) ? name.replace(/\.[a-z0-9]+$/i, ext) : `${name}${ext}`;
}

/** Nén ảnh lớn (> 300 KB, trừ GIF/SVG) sang WebP/JPEG trên trình duyệt trước khi upload. */
export async function compressImage(file: File): Promise<File> {
  if (!file.type.startsWith("image/") || SKIP_TYPES.has(file.type) || file.size <= MIN_COMPRESS_BYTES) {
    return file;
  }
  if (typeof createImageBitmap !== "function" || typeof document === "undefined") return file;
  let bmp: ImageBitmap | null = null;
  try {
    bmp = await createImageBitmap(file);
    const { width, height } = fitSize(bmp.width, bmp.height);
    const canvas = document.createElement("canvas");
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return file;
    ctx.drawImage(bmp, 0, 0, width, height);
    const webp = await toBlob(canvas, "image/webp", 0.85);
    const blob = webp && webp.type === "image/webp" ? webp : await toBlob(canvas, "image/jpeg", 0.85);
    if (!blob || blob.size >= file.size) return file;
    const ext = blob.type === "image/webp" ? ".webp" : ".jpg";
    return new File([blob], renameExt(file.name, ext), { type: blob.type, lastModified: file.lastModified });
  } catch {
    return file;
  } finally {
    bmp?.close();
  }
}
