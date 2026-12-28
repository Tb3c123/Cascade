import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/overview/htmlBridge.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { resolveReportRef, injectLinkBridge, hasLocalReportAssets, inlineReportAssets } = await import(
  `data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`
);

test("resolveReportRef chuẩn hóa link file:// và đường dẫn tương đối trong báo cáo", () => {
  assert.equal(
    resolveReportRef(".ai/REPORT-gd3.html", "file:///mnt/disk1/Workspace/HomeTheater/.ai/screenshots/tv-home.png"),
    "/mnt/disk1/Workspace/HomeTheater/.ai/screenshots/tv-home.png",
  );
  assert.equal(resolveReportRef(".ai/REPORT-gd3.html", "screenshots/tv-home.png"), ".ai/screenshots/tv-home.png");
  assert.equal(resolveReportRef(".ai/REPORT-gd3.html", "../docs/SPEC.md#sec"), "docs/SPEC.md");
  assert.equal(resolveReportRef(".ai/REPORT-gd3.html", "https://example.com/a.png"), null);
  assert.equal(resolveReportRef(".ai/REPORT-gd3.html", "#section"), null);
  assert.equal(
    resolveReportRef("/mnt/disk1/Workspace/Wedding/.ai/REPORT.html", "screenshots/a.png"),
    "/mnt/disk1/Workspace/Wedding/.ai/screenshots/a.png",
  );
  assert.equal(
    resolveReportRef("/mnt/disk1/Workspace/Wedding/.ai/REPORT.html", "../docs/a.png"),
    "/mnt/disk1/Workspace/Wedding/docs/a.png",
  );
});

test("injectLinkBridge chèn script postMessage trước </body>", () => {
  const res = injectLinkBridge("<html><body><a href='a.png'>x</a></body></html>");
  assert.match(res, /cascade-open.*<\/body><\/html>$/);
});

test("hasLocalReportAssets và inlineReportAssets bỏ qua khi chỉ có ảnh ngoài hoặc không có ảnh", async () => {
  const html = '<html><body><img src="data:image/png;base64,AA=="><img src="shots/a.png"></body></html>';
  assert.equal(hasLocalReportAssets(html, ".ai/REPORT.html"), true);
  const plain = '<html><body><img src="data:image/png;base64,AA=="></body></html>';
  assert.equal(hasLocalReportAssets(plain, ".ai/REPORT.html"), false);
  const res = await inlineReportAssets(plain, ".ai/REPORT.html", null, false);
  assert.equal(res.html, plain);
});

test("inlineReportAssets kiểm tra lại ảnh bằng fetch không cache mỗi lần", async () => {
  const originalFetch = globalThis.fetch;
  const originalReader = globalThis.FileReader;
  const requests = [];
  globalThis.fetch = async (url, options) => {
    requests.push({ url, options });
    return new Response(new Blob([`image-${requests.length}`]), { status: 200 });
  };
  globalThis.FileReader = class {
    readAsDataURL(blob) {
      blob.text().then((value) => {
        this.result = `data:image/png,${value}`;
        this.onload();
      });
    }
  };
  try {
    const html = '<img src="shot.png">';
    const first = await inlineReportAssets(html, "/report.html", "ws", false);
    const second = await inlineReportAssets(html, "/report.html", "ws", false);
    assert.equal(requests.length, 2);
    assert.equal(requests[0].options.cache, "no-cache");
    assert.equal(requests[0].options.credentials, "same-origin");
    assert.match(first.html, /image-1/);
    assert.match(second.html, /image-2/);
  } finally {
    globalThis.fetch = originalFetch;
    globalThis.FileReader = originalReader;
  }
});
