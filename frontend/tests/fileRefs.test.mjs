import assert from "node:assert/strict";
import test from "node:test";
import { transform } from "esbuild";
import fs from "node:fs";

const src = fs.readFileSync(new URL("../src/shared/fileRefs.ts", import.meta.url), "utf8");
const { code } = await transform(src, { loader: "ts", format: "esm" });
const m = await import(`data:text/javascript,${encodeURIComponent(code)}`);

test("nhận đúng tên tệp và số dòng", () => {
  assert.equal(m.parseFileRef(".ai/PLAN-D.md"), ".ai/PLAN-D.md");
  assert.equal(m.parseFileRef("backend/src/main.rs:42"), "backend/src/main.rs#L42");
  assert.equal(m.parseFileRef("file:///mnt/a/b.ts#L3-L9"), "/mnt/a/b.ts#L3");
  assert.equal(m.parseFileRef("cli_update.py"), "cli_update.py");
});

test("không nhầm lệnh, URL, chuỗi nguy hiểm", () => {
  for (const s of ["cargo test", "https://x.com/a.html", "javascript:alert(1).js", 'a".md', "<b>.md", "v0.3.0", ".env", "/api/updates"])
    assert.equal(m.parseFileRef(s), null, s);
});

test("thẻ tệp: chỉ .md và file://, bỏ khối mã, không trùng", () => {
  const out = m.extractArtifacts("`.ai/PLAN.md` `.ai/PLAN.md` `a.rs` [mã](file:///x/a.rs)\n```\n`b.md`\n```");
  assert.deepEqual(out.map((a) => a.path), [".ai/PLAN.md", "/x/a.rs"]);
});

test("lấy đủ báo cáo HTML trong .ai, không trùng", () => {
  const text = "Cũ .ai/PLAN.html. Mới [x](file:///mnt/a/Dự án/.ai/REPORT.html), `.ai/artifacts/báo-cáo.html` và .ai/PLAN.html";
  assert.deepEqual(m.extractHtmlReports(text), [".ai/PLAN.html", ".ai/REPORT.html", ".ai/artifacts/báo-cáo.html"]);
  assert.deepEqual(m.extractHtmlReports("[x](file:///mnt/a/.ai/REPORT.html)"), ["/mnt/a/.ai/REPORT.html"]);
  assert.deepEqual(m.extractHtmlReports("src/index.html, .ai/PLAN.md, .ai/a.htmlx"), []);
});
