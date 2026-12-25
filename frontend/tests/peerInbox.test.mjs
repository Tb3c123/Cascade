import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/teams/issues/peer/peerModel.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const model = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
const peer = (run_id, joined_room_id, status = "pending") => ({ run_id, joined_room_id, status });
const item = (kind, run_id) => ({ kind, run_id });

test("peerForRoom: phòng đã tham gia chỉ thấy việc của mình, phòng Host thấy tất cả", () => {
  const list = [peer("1", "a"), peer("2", "b"), peer("3", "a")];
  assert.deepEqual(model.peerForRoom(list, "a").map((i) => i.run_id), ["1", "3"]);
  assert.equal(model.peerForRoom(list).length, 3);
  assert.deepEqual(model.peerForRoom(list, "khác"), []);
});

test("pendingPeer bỏ việc đã nhận hoặc đã bỏ qua", () => {
  const list = [peer("1", "a"), peer("2", "a", "approved"), peer("3", "a", "dismissed")];
  assert.deepEqual(model.pendingPeer(list).map((i) => i.run_id), ["1"]);
});

test("shortHash lấy 12 ký tự đầu", () => {
  assert.equal(model.shortHash("0123456789abcdef0123"), "0123456789ab");
  assert.equal(model.shortHash("abc"), "abc");
});

test("inboxBadge cộng Issue chờ duyệt với việc Peer chờ duyệt", () => {
  const items = [item("in_review"), item("in_review"), item("run_failed", "9")];
  assert.equal(model.inboxBadge(items, [peer("1", "a"), peer("2", "b"), peer("3", "a", "approved")]), 5);
  assert.equal(model.inboxBadge([], []), 0);
});

test("inboxBadge không đếm hai lần một lượt đang chờ đã có trong hộp duyệt", () => {
  const items = [item("run_queued", "1"), item("run_queued", "7")];
  assert.equal(model.inboxBadge(items, [peer("1", "a")]), 2);
});
