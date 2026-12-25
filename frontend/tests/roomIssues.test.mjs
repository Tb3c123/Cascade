import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

async function load(path) {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
}
const model = await load("../src/teams/issues/issueModel.ts");
const { applyRoomEvent } = await load("../src/teams/roomEvents.ts");
const issue = (id, status, extra = {}) => ({ id, status, code: id, title: id, priority: "medium", updated_at: 1, report_url: "", assignee_agent_id: "", assignee_member_id: "", ...extra });
const run = (id, issue_id, status, created_at, extra = {}) => ({ id, issue_id, status, created_at, summary: "", error: "", artifact_id: "", finished_at: null, ...extra });
const empty = { room: {}, channels: [], members: [], online_member_ids: [], messages: [], tasks: [] };

test("groupByStatus đủ 5 cột đúng thứ tự, filterIssues theo ưu tiên và phụ trách", () => {
  const issues = [issue("a", "done"), issue("b", "todo", { priority: "high", assignee_agent_id: "ag" }), issue("c", "todo")];
  const cols = model.groupByStatus(issues);
  assert.deepEqual(cols.map((c) => c.status), ["backlog", "todo", "in_progress", "in_review", "done"]);
  assert.deepEqual(cols.map((c) => c.items.length), [0, 2, 0, 0, 1]);
  assert.deepEqual(model.filterIssues(issues, "high", "a:ag").map((i) => i.id), ["b"]);
  assert.equal(model.filterIssues(issues, "", "").length, 3);
});

test("inboxItems: chờ duyệt, lượt chờ, chỉ tính lỗi mới nhất của Issue chưa xong", () => {
  const issues = [issue("r", "in_review"), issue("q", "todo"), issue("f", "todo"), issue("old", "todo"), issue("d", "done")];
  const runs = [run("1", "q", "queued", 1), run("2", "f", "failed", 2), run("3", "old", "failed", 3), run("4", "old", "completed", 4), run("5", "d", "failed", 5)];
  const got = model.inboxItems(issues, runs).map((i) => `${i.kind}:${i.issue_id}`).sort();
  assert.deepEqual(got, ["in_review:r", "run_failed:f", "run_queued:q"]);
});

test("latestProgress và artifactId", () => {
  assert.equal(model.latestProgress('["đọc mã","chạy test"]'), "chạy test");
  assert.equal(model.latestProgress('[{"label":"Bash"}]'), "Bash");
  assert.equal(model.latestProgress("hỏng"), "");
  assert.equal(model.artifactId(issue("a", "todo", { report_url: "/api/rooms/rm_1/artifacts/art_9" }), []), "art_9");
  assert.equal(model.artifactId(issue("a", "todo"), [run("1", "a", "completed", 1, { artifact_id: "art_1" })]), "art_1");
});

test("WS issue_upserted và run_updated thêm rồi thay theo ID, snapshot cũ không có mảng", () => {
  const up = (status) => ({ type: "issue_upserted", issue: issue("a", status) });
  const next = applyRoomEvent(applyRoomEvent(empty, up("todo")), up("done"));
  assert.deepEqual(next.issues.map((i) => i.status), ["done"]);
  const ran = applyRoomEvent(applyRoomEvent(next, { type: "run_updated", run: run("1", "a", "running", 1) }), { type: "run_updated", run: run("1", "a", "completed", 1) });
  assert.deepEqual(ran.runs.map((r) => r.status), ["completed"]);
});

test("WS member_revoked, agent_upserted giữ local, comment_created chống trùng", () => {
  const snap = { ...empty, members: [{ id: "m1" }, { id: "m2" }], online_member_ids: ["m1", "m2"], agents: [{ id: "g", name: "A", local: { cli: "claude" } }] };
  const gone = applyRoomEvent(snap, { type: "member_revoked", member_id: "m2" });
  assert.deepEqual([gone.members.map((m) => m.id), gone.online_member_ids], [["m1"], ["m1"]]);
  const renamed = applyRoomEvent(gone, { type: "agent_upserted", agent: { id: "g", name: "B" } });
  assert.deepEqual(renamed.agents[0], { id: "g", name: "B", local: { cli: "claude" } });
  assert.equal(applyRoomEvent(renamed, { type: "agent_removed", agent_id: "g" }).agents.length, 0);
  const ev = { type: "comment_created", issue_id: "a", comment: { id: "c1", created_at: 1 } };
  assert.equal(applyRoomEvent(applyRoomEvent(renamed, ev), ev).comments.a.length, 1);
});
