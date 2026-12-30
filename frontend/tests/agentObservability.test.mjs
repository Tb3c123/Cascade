import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

async function load(path) {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
}
const o = await load("../src/shared/observability.ts");
const k = await load("../src/shared/messageSkills.ts");
const w = await load("../src/chat/workerRuns.ts");

test("đồng hồ bù lệch giờ máy chủ", () => {
  o.syncServerClock(5000, 1000);
  assert.equal(o.serverNow(1010), 5010);
  assert.equal(o.formatClock(o.elapsedSecs(4758, o.serverNow(1010))), "04:12");
  o.syncServerClock(undefined);
  assert.equal(o.serverNow(1010), 5010);
  assert.equal(o.elapsedSecs(10, 5), 0);
  assert.equal(o.formatClock(4325), "72:05");
});

test("cảnh báo treo từ 600 giây theo bước hoặc im lặng", () => {
  const quiet = { last_event_at: 1000 };
  assert.equal(o.isStalled(quiet, 1599), false);
  assert.equal(o.isStalled(quiet, 1600), true);
  const step = { step: "npm test", step_started_at: 1000, last_event_at: 1590 };
  assert.equal(o.isStalled(step, 1600), true);
  assert.equal(o.isStalled({ ...step, step: null }, 1600), false);
  assert.equal(o.isStalled({ ...quiet, waiting_workers: true }, 9999), false);
  assert.equal(o.isStalled({ ...quiet, queued: true }, 9999), false);
});

test("gộp run_info: bước theo danh sách, hoạt động lấy mốc mới nhất", () => {
  const listed = { run_id: "r", step: "b", last_event_at: 10 };
  assert.deepEqual(o.mergeRunInfo(listed, { run_id: "r", step: "a", last_event_at: 20 }), { ...listed, last_event_at: 20 });
  assert.equal(o.mergeRunInfo(listed, { run_id: "mới", last_event_at: 1 }).run_id, "mới");
  assert.equal(o.mergeRunInfo(undefined, null), null);
});

test("Skill: lọc theo worker và 'read' thắng 'assigned'", () => {
  const base = { slug: "s", source: "kit", at: 1 };
  let map = k.mergeSkillMaps({}, { m: [{ ...base, kind: "assigned" }, { ...base, kind: "assigned", worker_id: "w1" }] });
  map = k.mergeSkillMaps(map, { m: [{ ...base, kind: "read" }] });
  map = k.mergeSkillMaps(map, { m: [{ ...base, kind: "assigned" }] });
  assert.deepEqual(k.skillsFor(map.m, null).map((s) => s.kind), ["read"]);
  assert.deepEqual(k.skillsFor(map.m, "w1").map((s) => s.kind), ["assigned"]);
  assert.deepEqual(k.skillsFor(undefined, null), []);
});

test("snapshot không nhân đôi chữ; phát lại không đóng dấu hoạt động mới", () => {
  const card = { worker_id: "w1", cli: "codex", role: "qa", status: "running", thinking: "", text: "abc", started_at: 5, last_event_at: 7 };
  let map = w.applySnapshotWorkers({}, "m", [card]);
  assert.equal(map.m[0].text, "");
  map = w.updateWorkers(map, { message_id: "m", worker_id: "w1", cli: "codex", role: "qa", phase: "token", text: "abc" }, false);
  assert.deepEqual([map.m[0].text, map.m[0].started_at, map.m[0].last_event_at], ["abc", 5, 7]);
});
