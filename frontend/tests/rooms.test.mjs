import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

async function load(path) {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
}
const { parseRoomUrl } = await load("../src/api/rooms.ts");
const { applyRoomEvent, safeLink } = await load("../src/teams/roomEvents.ts");
const full = { hostUrl: "https://cascade.example.com", roomId: "rm_8f3a" };

test("parseRoomUrl nhận URL đầy đủ, dấu / cuối, localhost và nhập rời", () => {
  assert.deepEqual(parseRoomUrl("https://cascade.example.com/room/rm_8f3a"), full);
  assert.deepEqual(parseRoomUrl("  https://cascade.example.com/room/rm_8f3a/ "), full);
  assert.deepEqual(parseRoomUrl("cascade.example.com/room/rm_8f3a"), full);
  assert.deepEqual(parseRoomUrl("https://cascade.example.com/ rm_8f3a"), full);
  assert.deepEqual(parseRoomUrl("http://localhost:8098/room/rm_1234"), { hostUrl: "http://localhost:8098", roomId: "rm_1234" });
});

test("parseRoomUrl từ chối URL sai", () => {
  for (const bad of ["", "abc", "https://cascade.example.com", "https://x.example/room/", "https://x.example/room/abc",
    "ftp://x.example/room/rm_1", "javascript://x/room/rm_1", "https://u:p@x.example/room/rm_1", "http:// /room/rm_1"]) {
    assert.equal(parseRoomUrl(bad), null, bad);
  }
});

const empty = { room: {}, channels: [], members: [], online_member_ids: [], messages: [], tasks: [] };

test("applyRoomEvent: presence và chống trùng tin nhắn, kênh", () => {
  const on = applyRoomEvent(empty, { type: "presence", online_member_ids: ["a", "b"] });
  assert.deepEqual(on.online_member_ids, ["a", "b"]);
  const msg = { type: "message_created", message: { id: "m1", body: "chào" } };
  const once = applyRoomEvent(on, msg);
  assert.equal(applyRoomEvent(once, msg).messages.length, 1);
  const ch = { type: "channel_created", channel: { id: "c1", name: "UI" } };
  assert.equal(applyRoomEvent(applyRoomEvent(once, ch), ch).channels.length, 1);
  assert.equal(empty.messages.length, 0);
});

test("applyRoomEvent: task_upserted thêm rồi thay theo ID", () => {
  const task = (status) => ({ type: "task_upserted", task: { id: "t1", status } });
  const next = applyRoomEvent(applyRoomEvent(empty, task("todo")), task("done"));
  assert.deepEqual(next.tasks, [{ id: "t1", status: "done" }]);
});

test("safeLink chỉ cho http(s), đường dẫn tương đối theo máy Host", () => {
  assert.equal(safeLink("/s/abc", "https://host.example"), "https://host.example/s/abc");
  assert.equal(safeLink("javascript:alert(1)", "https://host.example"), null);
  assert.equal(safeLink("", "https://host.example"), null);
});
