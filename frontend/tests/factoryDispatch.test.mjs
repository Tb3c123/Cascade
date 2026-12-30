import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

// React giả giữ state theo thứ tự gọi: gọi lại hook để đọc trạng thái mới, effect chạy ngay.
const fakeReact = {
  name: "fake-react",
  setup(b) {
    b.onResolve({ filter: /^react$/ }, () => ({ path: "react", namespace: "fake" }));
    b.onLoad({ filter: /.*/, namespace: "fake" }, () => ({ contents: `
      let slots = [], at = 0;
      export const render = (hook) => { at = 0; return hook(); };
      export const reset = () => { slots = []; };
      export const useState = (v) => { const i = at++; if (!(i in slots)) slots[i] = v; return [slots[i], (n) => { slots[i] = n; }]; };
      export const useEffect = (fn) => fn();` }));
  },
};
const src = fileURLToPath(new URL("../src", import.meta.url));
const contents = ["factory/useDispatch", "factory/useFactoryLaunch", "factory/store", "factory/badge", "sidebar/threadList"]
  .map((p) => `export * from "./${p}";`).join("") + 'export { render, reset } from "react";';
const out = await build({ stdin: { contents, resolveDir: src, loader: "ts" }, bundle: true, format: "esm", write: false, platform: "node", plugins: [fakeReact] });
const m = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

const snap = (thread_id, extra = {}) => ({ session_id: "s1", thread_id, rev: 1, status: "proposed", gate: "plan_approval", round: 0, max_rounds: 3, steps: [], ...extra });
const moved = snap("new", { rev: 2, status: "active", gate: null, source_thread_id: "src" });
const row = (id, extra = {}) => ({ id, workflow: "chat", kind: "personal", archived_at: null, pinned_at: null, preferred_cli: "claude", preferred_tier: "deep", ...extra });
const reply = (status, body) => new Response(JSON.stringify(body), { status, headers: { "content-type": "application/json" } });

test("chia nhóm Trao đổi và Factory, nhãn trạng thái", () => {
  const lanes = m.splitLanes([row("a"), row("b", { workflow: "factory" }), row("c", { workflow: undefined })]);
  assert.deepEqual([lanes.chat.map((t) => t.id), lanes.factory.map((t) => t.id)], [["a", "c"], ["b"]]);
  const label = (status, round = 1) => m.badgeLabel({ status, round, max_rounds: 3 });
  assert.equal(label("active", 0), "Đang chạy · V1/3");
  assert.deepEqual(["waiting_po", "done", "cancelled", "proposed"].map((s) => label(s)), ["Chờ PO", "Đã xong", "Đã hủy", "Chờ duyệt"]);
});

test("nhãn Sidebar theo ảnh chụp mới và không mất khi đọc lại chat", () => {
  const rows = [row("new", { workflow: "factory" }), row("a")];
  const seen = new WeakSet();
  const current = snap("new", { status: "done", round: 2 });
  const next = m.applyBadges(rows, () => current, seen);
  assert.equal(next[0].factory_badge.status, "done");
  assert.equal(next[1], rows[1]);
  assert.equal(m.applyBadges(next, () => current, seen), next);
  assert.equal(m.upsertRow(next, row("new", { workflow: "factory" }))[0].factory_badge.status, "done");
});

test("ảnh chụp đã chuyển đi đóng Dock đề xuất ở phòng nguồn", () => {
  m.publishFactory(snap("src"));
  m.publishFactory(moved);
  assert.equal(m.readFactory("src"), null);
  assert.equal(m.readFactory("new").status, "active");
});

async function dispatch(responses) {
  m.reset();
  const bodies = [], done = [];
  globalThis.fetch = async (_url, init) => { bodies.push(JSON.parse(init.body)); return responses.shift(); };
  const chat = { current: { onDispatched: (thread, created) => done.push([thread.id, created, thread.factory_badge.status]) } };
  const use = () => m.render(() => m.useDispatch(snap("src"), chat));
  await use().run();
  return { bodies, done, use };
}
const ok = (created) => reply(200, { thread: row("new", { workflow: "factory" }), factory: moved, created });

test("điều lệnh: trả Thread mới kèm cờ created, mặc định không dùng worktree", async () => {
  for (const created of [true, false]) {
    m.publishFactory(snap("src", { session_id: `s${created}` }));
    const r = await dispatch([ok(created)]);
    assert.deepEqual(r.bodies, [{ session_id: "s1", worktree: false }]);
    assert.deepEqual(r.done, [["new", created, "active"]]);
    assert.equal(m.readFactory("src"), null);
  }
});

test("409 cây mã bận: báo rõ, tự bật worktree, bấm lại là chạy song song", async () => {
  const r = await dispatch([reply(409, { code: "factory_tree_busy", error: "bận", message: "bận" }), ok(true)]);
  const state = r.use();
  assert.deepEqual([state.treeBusy, state.worktree, state.error], [true, true, "Dự án đang có Factory chạy trên cây mã chính."]);
  assert.equal(r.done.length, 0);
  await state.run();
  assert.equal(r.bodies[1].worktree, true);
  assert.deepEqual(r.done, [["new", true, "active"]]);
});

test("chỉ gửi tin cho Lead khi created, sau khi Thread mới đã nạp tin giao việc", async () => {
  for (const created of [true, false]) {
    m.reset();
    const sent = [], opened = [];
    let deps = { activeId: "src", ready: true, messages: [{ thread_id: "src" }], upsert: () => {}, open: (id) => opened.push(id), inject: () => {},
      sendTurn: async (id, req) => sent.push([id, req.cli, req.content]) > 0 };
    const use = () => m.render(() => m.useFactoryLaunch(deps));
    use()(row("new"), created);
    deps = { ...deps, activeId: "new", messages: [] };
    use();
    assert.equal(sent.length, 0);
    deps = { ...deps, messages: [{ thread_id: "new" }] };
    use();
    use();
    assert.deepEqual(opened, ["new"]);
    assert.deepEqual(sent, created ? [["new", "claude", "Tiếp tục triển khai theo kế hoạch đã duyệt."]] : []);
  }
});
