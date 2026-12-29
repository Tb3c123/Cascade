import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const load = async (path) => {
  const entry = fileURLToPath(new URL(`../src/${path}`, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
};
const { mergeLatest, prependOlder } = await load("chat/messagePaging.ts");
const { optimisticTurn, startTurn } = await load("chat/optimisticTurn.ts");

const msg = (seq, id = `m${seq}`, content = "") => ({ id, seq, content });
const page = (items, has_older = false, total_count = items.length) => ({ items, has_older, total_count });
const ids = (s) => s.messages.map((m) => m.id);

test("chèn trang cũ lên đầu, không lặp tin theo id", () => {
  const state = { messages: [msg(3), msg(4)], hasOlder: true, totalCount: 4 };
  const next = prependOlder(state, page([msg(1), msg(2), msg(3)], false, 4));
  assert.deepEqual(ids(next), ["m1", "m2", "m3", "m4"]);
  assert.equal(next.hasOlder, false);
  assert.equal(prependOlder(state, page([], true, 4)).hasOlder, false);
});

test("nạp lại giữ trang cũ, cập nhật tin trùng id và bỏ tin tạm", () => {
  const state = { messages: [msg(1), msg(2), msg(3, "tmp-user"), msg(4, "a4")], hasOlder: false, totalCount: 4 };
  const next = mergeLatest(state, page([msg(3, "u3"), msg(4, "a4", "xong"), msg(5, "s5")], true, 5));
  assert.deepEqual(ids(next), ["m1", "m2", "u3", "a4", "s5"]);
  assert.equal(next.messages[3].content, "xong");
  assert.deepEqual([next.hasOlder, next.totalCount], [false, 5]);
});

test("nạp lại khi chưa có trang cũ thì theo has_older của trang mới", () => {
  const next = mergeLatest({ messages: [msg(8)], hasOlder: false, totalCount: 1 }, page([msg(8), msg(9)], true, 9));
  assert.equal(next.hasOlder, true);
});

test("lượt vừa gửi nhận seq thật của máy chủ dù chỉ tải trang cuối", () => {
  const base = { thread_id: "t", run_id: "", cli: null, status: "pending", created_at: 1 };
  const sent = optimisticTurn(base, "tmp", 90, "chào");
  assert.deepEqual(sent.map((m) => m.seq), [91, 92]);
  const [user, ai] = startTurn(sent, "tmp", { run_id: "r", message_id: "a", cli: "claude", user_seq: 93, assistant_seq: 94 });
  assert.deepEqual([user.seq, user.status, ai.id, ai.seq, ai.status], [93, "done", "a", 94, "running"]);
});
