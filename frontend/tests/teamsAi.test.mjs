import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

async function load(path) {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
}
const ai = await load("../src/teams/ai/model.ts");
const ping = await load("../src/teams/pingModel.ts");
const { applyRoomEvent } = await load("../src/teams/roomEvents.ts");
const member = (extra = {}) => ({ id: "a", display_name: "Minh", device_label: "Mac", role: "member", ...extra });

test("6 trạng thái suy từ ping_status + hold", () => {
  const of = (ping_status, hold) => ai.aiState({ ping_status, hold });
  assert.deepEqual([of("sent"), of("acked"), of("acked", "plan_ready"), of("acked", "limit"), of("working"), of("replied"), of("acked", "stopped")],
    ["queued", "waiting_approval", "paused_waiting_human", "paused_waiting_human", "working", "done", "stopped"]);
  assert.equal(of("working", "plan_ready"), "working");
  assert.equal(of("replied", "stopped"), "done");
  assert.equal(of(""), null);
});

test("trạng thái suy từ issue_run.status", () => {
  const states = ["queued", "running", "completed", "failed", "cancelled"].map((run) => ai.aiState({ run }));
  assert.deepEqual(states, ["queued", "working", "done", "stopped", "stopped"]);
});

test("nhãn trên tin ping", () => {
  const text = (hold) => ping.pingState({ target_kind: "ai", ping_status: "acked", hold }, false, "NAS").text;
  assert.deepEqual([text("plan_ready"), text("limit"), text("stopped")], ["Kế hoạch chờ duyệt", "Chạm mốc phanh · chờ chủ máy", "Đã dừng"]);
});

test("nhãn Presence và chính sách AI trong popup @", () => {
  const presence = (status) => ai.presenceLabel(member({ status, runtime_seen_at: 1 }), []);
  assert.deepEqual(["online", "away", "busy", "offline"].map(presence), ["Trực tuyến", "Vắng mặt", "Bận", "Ngoại tuyến"]);
  assert.equal(ai.aiPolicyLabel({ ai_mode: "manual", presence: "away" }), "Duyệt tay");
  assert.equal(ai.aiPolicyLabel({ ai_mode: "away_plan", presence: "away" }), "Vắng mặt · Tự lập kế hoạch");
  assert.equal(ai.aiPolicyLabel({ ai_mode: "away_plan", presence: "online" }), "Duyệt tay");
  assert.equal(ai.aiPolicyLabel({ ai_mode: "paused", presence: "online" }), "AI tạm dừng — sẽ nằm chờ duyệt");
  const halted = ai.composerMembers({ room: { ai_halted_at: 5 }, members: [member()] });
  assert.equal(ai.aiPolicyLabel(halted[0]), "AI tạm dừng — sẽ nằm chờ duyệt");
});

test("tương thích Host 0.41: thiếu hold, ai_mode, status", () => {
  assert.equal(ai.aiState({ ping_status: "acked" }), "waiting_approval");
  assert.equal(ai.aiPolicyLabel(member()), "Duyệt tay");
  assert.equal(ai.presenceLabel(member(), ["a"]), "Trực tuyến");
  assert.equal(ai.presenceLabel(member(), []), "Ngoại tuyến");
  // Máy chưa gửi nhịp tim: danh sách đang nối thắng `status` lúc chụp snapshot.
  assert.equal(ai.presenceLabel(member({ status: "offline", presence: "online" }), ["a"]), "Trực tuyến");
});

test("sự kiện WS member_updated và ai_halted", () => {
  const snap = { room: { id: "r" }, members: [member()] };
  const updated = applyRoomEvent(snap, { type: "member_updated", member: member({ presence: "busy" }) });
  assert.deepEqual([updated.members.length, updated.members[0].presence], [1, "busy"]);
  const halted = applyRoomEvent(snap, { type: "ai_halted", ai_halted_at: 9, ai_halted_by: "Lead" });
  assert.deepEqual(halted.room, { id: "r", ai_halted_at: 9, ai_halted_by: "Lead" });
});

test("resolvePlanRef hợp nhất GET /api/rooms/local/plans cho cả Host và Member", () => {
  const fromLocal = ai.resolvePlanRef(
    [{ msg_id: "m1", thread_id: "thr_plan", plan_hash: "sha256:abc" }],
    { id: "m1" },
  );
  assert.deepEqual(fromLocal, { planThread: "thr_plan", hash: "sha256:abc" });
  const fallback = ai.resolvePlanRef([], { id: "m2", plan_thread_id: "thr_msg", plan_hash: "h2" });
  assert.deepEqual(fallback, { planThread: "thr_msg", hash: "h2" });
});
