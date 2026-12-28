import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

async function load(path) {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
}
const { groupNotifications, isViewing } = await load("../src/notifications/notificationModel.ts");
const ping = await load("../src/teams/pingModel.ts");
const { commandIssue } = await load("../src/teams/chatCommand.ts");

const note = (id, extra = {}) => ({ id, kind: "message", title: "Minh ở # backend", body: "", host_url: "", room_id: "r", channel_id: "c1", created_at: id, ...extra });

test("gộp tin thường theo kênh, giữ riêng ping, trả lời và lượt chạy", () => {
  const list = [note(1), note(2), note(3), note(4, { channel_id: "c2", title: "Linh ở # ui-ux" }), note(5, { kind: "ping" }),
    note(6, { kind: "reply" }), note(7, { kind: "run_done" }), note(8, { kind: "run_failed" })];
  const groups = groupNotifications(list);
  assert.deepEqual(groups.map((g) => g.ids), [[8], [7], [6], [5], [4], [3, 2, 1]]);
  assert.equal(groups.at(-1).text, "3 tin mới ở # backend");
  assert.equal(groups.at(-1).unread, 3);
  assert.equal(groups.at(-2).text, "Linh ở # ui-ux");
});

test("tin đã đọc không cộng vào số tin mới, cùng kênh khác máy Host không gộp", () => {
  const groups = groupNotifications([note(1, { read_at: 9 }), note(2, { read_at: 9 }), note(3), note(4, { host_url: "https://host" })]);
  assert.deepEqual(groups.map((g) => [g.ids, g.unread]), [[[4], 1], [[3], 1], [[2, 1], 0]]);
  assert.equal(groups.at(-1).text, "2 tin ở # backend");
});

test("isViewing: đúng chat, đúng phòng và kênh hoặc Issue", () => {
  const room = { hostUrl: "", roomId: "r", channelId: "c1" };
  assert.equal(isViewing(note(1), { room }), true);
  assert.equal(isViewing(note(1, { channel_id: "c2" }), { room }), false);
  assert.equal(isViewing(note(1, { host_url: "https://host" }), { room }), false);
  assert.equal(isViewing(note(1, { issue_id: "i" }), { room }), false);
  assert.equal(isViewing(note(1, { issue_id: "i" }), { room: { hostUrl: "", roomId: "r", issueId: "i" } }), true);
  assert.equal(isViewing(note(1, { thread_id: "t" }), { threadId: "t" }), true);
  assert.equal(isViewing(note(1, { thread_id: "t" }), { threadId: null, room }), false);
});

test("nhãn Người vs AI theo target_kind và tin rep của AI", () => {
  const state = (ping_status, target_kind, ai = false) => ping.pingState({ ping_status, target_kind }, ai, "NAS");
  assert.equal(state("sent", "human").text, "Nhắn người");
  assert.equal(state("acked", "human").text, "Nhắn người");
  assert.equal(state("replied", "human").text, "Đã trả lời");
  assert.equal(state("working", "human").text, "AI của NAS đang làm");
  assert.deepEqual([state("sent", "").text, state("sent", "").tip, state("acked", "ai").tip], ["Chờ máy kia bấm chạy", "Đã gửi", "Máy đã nhận"]);
  assert.equal(state("replied", "ai", true).text, "AI của NAS đã trả lời");
  assert.equal(state("replied", "ai").text, "Đã trả lời");
  const replies = [{ id: "a", reply_to_id: "p1", kind: "ai" }, { id: "b", reply_to_id: "p2", kind: "" }];
  assert.deepEqual([...ping.aiRepliedIds(replies)], ["p1"]);
});

test("popup @: mỗi máy hai lựa chọn, Nhắn người đứng trước; /viec bỏ cả hậu tố (AI)", () => {
  const options = ping.mentionOptions([{ id: "a", display_name: "Mac" }]);
  assert.deepEqual(options.map((o) => [o.member.id, o.kind, ping.mentionName(o.member.display_name, o.kind)]),
    [["a", "human", "Mac"], ["a", "ai", "Mac (AI)"]]);
  assert.equal(commandIssue("@Mac (AI) Sửa nút lọc", "Mac").title, "Sửa nút lọc");
  assert.equal(commandIssue("Sửa @Mac nút lọc", "Mac").title, "Sửa nút lọc");
});
