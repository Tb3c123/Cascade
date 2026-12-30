import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/kanboard/filters.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { filterTasks, isClosedColumn, limitColumn } = await import(
  `data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`
);

const task = (id, title, date_modification) => ({ id, title, date_modification });
const tasks = [task(156, "Cầu nối MCP"), task(12, "PHÁT HÀNH v0.20.0"), task(7, "Sửa lỗi: phát hành v1 hỏng"), task(8, "Tài liệu")];
const ids = (list) => list.map((t) => t.id);

test("tìm theo tên hoặc #id, lọc Phát hành và dây chuyền", () => {
  assert.deepEqual(ids(filterTasks(tasks, "mcp", "all")), [156]);
  assert.deepEqual(ids(filterTasks(tasks, "#15", "all")), [156]);
  assert.deepEqual(ids(filterTasks(tasks, "8", "all")), [8]);
  assert.deepEqual(ids(filterTasks(tasks, "", "noRelease")), [156, 8]);
  assert.deepEqual(ids(filterTasks(tasks, "", "factory", { 8: { status: "done" } })), [8]);
  assert.deepEqual(ids(filterTasks(tasks, "", "factory")), []);
});

test("nhận ra cột đã đóng không phân biệt hoa thường", () => {
  for (const title of ["Done", "XONG", "Cancel", "Hủy"]) assert.ok(isClosedColumn(title), title);
  assert.ok(!isClosedColumn("Đang làm"));
});

test("cột đóng chỉ hiện 10 thẻ mới nhất cho tới khi mở rộng", () => {
  const many = Array.from({ length: 13 }, (_, i) => task(i + 1, `T${i + 1}`, i === 0 ? 999 : 100));
  const closed = limitColumn(many, true, false);
  assert.deepEqual(ids(closed.shown), [1, 13, 12, 11, 10, 9, 8, 7, 6, 5]);
  assert.equal(closed.hidden, 3);
  assert.equal(limitColumn(many, true, true).shown.length, 13);
  assert.equal(limitColumn(many, false, false).shown.length, 13);
});
