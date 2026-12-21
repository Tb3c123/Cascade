import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/overview/review/diffParse.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { parseDiff, lineKey } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

test("diff rỗng trả mảng rỗng", () => {
  assert.deepEqual(parseDiff(""), []);
  assert.deepEqual(parseDiff("\n\n"), []);
});

test("phân tích tệp thêm, xóa, sửa và đếm số dòng hai bên", () => {
  const sample = [
    "diff --git a/a.ts b/a.ts",
    "index 111..222 100644",
    "--- a/a.ts",
    "+++ b/a.ts",
    "@@ -10,3 +10,3 @@ fn()",
    " keep",
    "-old",
    "+new",
    "diff --git a/new.ts b/new.ts",
    "new file mode 100644",
    "+++ b/new.ts",
    "@@ -0,0 +1,1 @@",
    "+hello",
    "diff --git a/gone.ts b/gone.ts",
    "deleted file mode 100644",
    "--- a/gone.ts",
    "@@ -1,1 +0,0 @@",
    "-bye",
  ].join("\n");
  const files = parseDiff(sample);
  assert.equal(files.length, 3);
  assert.equal(files[0].status, "modified");
  assert.equal(files[0].add, 1);
  assert.equal(files[0].del, 1);
  assert.equal(lineKey(files[0].hunks[0].lines[0]), "n10");
  assert.equal(lineKey(files[0].hunks[0].lines[1]), "o11");
  assert.equal(lineKey(files[0].hunks[0].lines[2]), "n11");
  assert.equal(files[1].status, "added");
  assert.equal(files[2].status, "deleted");
  assert.equal(files[2].path, "gone.ts");
});

test("nhận diện tệp đổi tên và tệp nhị phân", () => {
  const sample = [
    "diff --git a/old.md b/new.md",
    "rename from old.md",
    "rename to new.md",
    "diff --git a/img.png b/img.png",
    "Binary files a/img.png and b/img.png differ",
  ].join("\n");
  const files = parseDiff(sample);
  assert.equal(files[0].status, "renamed");
  assert.equal(files[0].oldPath, "old.md");
  assert.equal(files[0].path, "new.md");
  assert.equal(files[1].binary, true);
});
