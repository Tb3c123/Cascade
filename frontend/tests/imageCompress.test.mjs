import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/composer/imageCompress.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { compressImage, fitSize } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

test("fitSize giữ tỷ lệ và kẹp cạnh lớn tối đa 1920", () => {
  assert.deepEqual(fitSize(800, 600), { width: 800, height: 600 });
  assert.deepEqual(fitSize(3840, 2160), { width: 1920, height: 1080 });
  assert.deepEqual(fitSize(1500, 3000), { width: 960, height: 1920 });
});

test("compressImage bỏ qua ảnh nhỏ, GIF và non-image", async () => {
  const small = new File([new Uint8Array(1024)], "a.png", { type: "image/png" });
  assert.equal(await compressImage(small), small);
  const gif = new File([new Uint8Array(500 * 1024)], "a.gif", { type: "image/gif" });
  assert.equal(await compressImage(gif), gif);
  const txt = new File(["hello"], "a.txt", { type: "text/plain" });
  assert.equal(await compressImage(txt), txt);
});
