import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/overview/htmlBridge.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { resolveReportRef, injectLinkBridge } = await import(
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
