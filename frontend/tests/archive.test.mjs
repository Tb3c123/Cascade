import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/sidebar/threadList.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { isFreeThread, mergeThreads, upsertRow, visibleWorkspaces } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

const row = (id, extra = {}) => ({ id, kind: "personal", workspace_id: null, archived_at: null, ...extra });
const ids = (list) => list.map((t) => t.id);

test("chat đã cất không quay lại danh sách chính khi đang mở xem", () => {
  const old = [row("a")];
  assert.equal(upsertRow(old, row("x", { archived_at: 5 })), old);
  assert.deepEqual(ids(upsertRow([row("a"), row("x")], row("x", { archived_at: 5 }))), ["a"]);
});

test("được mở lại (archived_at trống) thì lên đầu danh sách", () => {
  assert.deepEqual(ids(upsertRow([row("a")], row("x"))), ["x", "a"]);
});

test("danh sách tải về bỏ chat đã cất, kể cả chat ghim", () => {
  assert.deepEqual(ids(mergeThreads([row("a"), row("b", { archived_at: 1 })], [row("p", { archived_at: 2 })])), ["a"]);
});

test("bỏ Toàn Workspace; chat cũ của nó nằm ở nhóm Hội thoại", () => {
  assert.deepEqual(ids(visibleWorkspaces([{ id: "__root__" }, { id: "cascade" }])), ["cascade"]);
  assert.deepEqual([row("a"), row("b", { workspace_id: "__root__" }), row("c", { workspace_id: "p" })].map(isFreeThread), [true, true, false]);
});
