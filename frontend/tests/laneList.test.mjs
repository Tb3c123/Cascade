import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const src = fileURLToPath(new URL("../src", import.meta.url));
const contents = `
  export { LaneList } from "./sidebar/LaneList";
  export { useRoomNav } from "./useRoomNav";
  export { createElement } from "react";
  export { renderToStaticMarkup } from "react-dom/server";`;
const out = await build({ stdin: { contents, resolveDir: src, loader: "ts" }, bundle: true, format: "cjs", write: false, platform: "node", jsx: "automatic" });
const mod = { exports: {} };
new Function("module", "exports", "require", out.outputFiles[0].text)(mod, mod.exports, (await import("node:module")).createRequire(import.meta.url));
const m = mod.exports;

const row = (t) => m.createElement("b", { key: t.id }, t.id);
const html = (props) => m.renderToStaticMarkup(m.createElement(m.LaneList, { row, items: [], ...props }));
const noop = () => {};

test("dự án trống vẫn đủ hai nhóm, câu trống và nút tạo", () => {
  const out = html({ onCreateChat: noop, onCreateFactory: noop });
  for (const text of ['aria-label="Trao đổi"', 'aria-label="Factory"', "Chưa có phòng trao đổi", "Chưa có dây chuyền", 'aria-label="Tạo Factory"', "+ Trao đổi"])
    assert.ok(out.includes(text), text);
});

test("chia đúng nhóm, không có hàm tạo thì không có nút, đang lọc thì báo không khớp", () => {
  const out = html({ items: [{ id: "f1", workflow: "factory" }] });
  assert.ok(out.indexOf("<b>f1</b>") > out.indexOf('aria-label="Factory"'));
  assert.ok(!out.includes("<button") && !out.includes("Chưa có dây chuyền"));
  assert.ok(!html({ searching: true }).includes("Chưa có"));
});

test("Tạo Factory: đóng menu, về chat, bấm đúp chỉ tạo một thread", async () => {
  const calls = [];
  let release;
  const draft = { createAndSelect: (...args) => { calls.push(args); return new Promise((r) => { release = r; }); } };
  let nav;
  const Probe = () => { nav = m.useRoomNav((v) => calls.push(v), () => calls.push("close"), noop, draft); return null; };
  m.renderToStaticMarkup(m.createElement(Probe));
  const first = nav.createFactory("ws1");
  await nav.createFactory("ws1");
  assert.deepEqual(calls, ["close", "chat", ["ws1", undefined, { workflow: "factory" }]]);
  release("thr");
  await first;
  void nav.createFactory("ws1");
  assert.equal(calls.length, 6);
});
