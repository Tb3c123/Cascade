import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

async function load(path) {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
}
const ping = await load("../src/teams/pingModel.ts");
const { applyRoomEvent } = await load("../src/teams/roomEvents.ts");
const member = (id, display_name, device_label, role = "member") => ({ id, display_name, device_label, role });
const members = [member("h", "Lead", "NAS", "host"), member("a", "Minh", "Mac"), member("b", "Linh", "PC")];
const msg = (id, extra = {}) => ({ id, member_id: "h", body: id, ...extra });

test("định dạng trạng thái ping, commit và trích dẫn", () => {
  const state = (ping_status, target_kind, ai = false) => ping.pingState(msg("s", { ping_status, target_kind }), ai, "NAS")?.text ?? "";
  assert.deepEqual(["sent", "acked", "working", "replied", "", undefined].map((s) => state(s, "ai")),
    ["Chờ máy kia bấm chạy", "Chờ máy kia bấm chạy", "AI của NAS đang làm", "Đã trả lời", "", ""]);
  assert.equal(ping.memberLabel(members[1]), "Minh · Mac");
  assert.equal(ping.shortSha("8a4f2c1d9e"), "8a4f2c1");
  assert.equal(ping.quoteText("một\n  hai"), "một hai");
  assert.equal(ping.quoteText("abcdef", 3), "abc…");
});

test("gợi ý @ping: bỏ máy mình, lọc theo tên hoặc thiết bị, máy trực tuyến đứng trước", () => {
  const ids = (q) => ping.suggestMachines(members, ["b"], "h", q).map((m) => m.id);
  assert.deepEqual(ids(""), ["b", "a"]);
  assert.deepEqual(ids("MAC"), ["a"]);
  assert.deepEqual(ids("lead"), []);
  assert.equal(ping.selfMemberId(members), "h");
  assert.equal(ping.selfMemberId(members, "a"), "a");
});

test("mentionQuery chỉ nhận @ đầu từ, insertMention thay từ khóa hoặc chèn tại con trỏ", () => {
  assert.deepEqual(["@", "nhờ @Mi", "a@b.com", "@Minh xong"].map(ping.mentionQuery), ["", "Mi", null, null]);
  assert.equal(ping.insertMention("nhờ @Mi", 7, "Minh"), "nhờ @Minh ");
  assert.equal(ping.insertMention("xem", 3, "Linh"), "xem @Linh ");
  assert.equal(ping.insertMention("@L sửa lỗi", 2, "Linh"), "@Linh sửa lỗi");
});

test("pendingPings chỉ đếm tin ping máy mình chưa được trả lời", () => {
  const list = [msg("1", { target_member_id: "a", ping_status: "sent" }), msg("2", { target_member_id: "a", ping_status: "working" }),
    msg("3", { target_member_id: "a", ping_status: "replied" }), msg("4", { target_member_id: "b", ping_status: "sent" }),
    msg("5", { target_member_id: "a", member_id: "a", ping_status: "sent" })];
  assert.deepEqual(ping.pendingPings(list, "a").map((m) => m.id), ["1", "2"]);
  assert.deepEqual(ping.pendingPings(list, ""), []);
});

test("self-claim mặc định CLI auto, chế độ edit, chỉ Issue còn mở", () => {
  assert.deepEqual(ping.defaultChoice("w1"), { workspace_id: "w1", cli: "auto", execution_mode: "edit" });
  assert.equal(ping.defaultChoice(null).workspace_id, "");
  assert.deepEqual(["backlog", "todo", "in_progress", "in_review", "done"].filter(ping.claimable), ["backlog", "todo"]);
});

const empty = { room: { id: "r", invite_code: "abc" }, channels: [], members: [], online_member_ids: [], messages: [], tasks: [] };

test("WS room_updated giữ mã mời, message_updated thay theo ID ở chat và bình luận", () => {
  const room = applyRoomEvent(empty, { type: "room_updated", room: { id: "r", git_push_mode: "pr" } }).room;
  assert.deepEqual(room, { id: "r", invite_code: "abc", git_push_mode: "pr" });
  const snap = { ...empty, messages: [msg("m", { ping_status: "sent" })], comments: { i: [msg("c", { issue_id: "i" })] } };
  const acked = applyRoomEvent(snap, { type: "message_updated", message: msg("m", { ping_status: "acked" }) });
  assert.deepEqual(acked.messages.map((m) => m.ping_status), ["acked"]);
  const comment = applyRoomEvent(acked, { type: "message_updated", message: msg("c", { issue_id: "i", body: "mới" }) });
  assert.deepEqual([comment.comments.i[0].body, comment.messages.length], ["mới", 1]);
});
