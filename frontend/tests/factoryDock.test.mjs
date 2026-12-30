import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/factory/model.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const m = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

const step = (id, stage, round_no, status, extra = {}) =>
  ({ id, seq: Number(id), stage, round_no, status, defects: 0, worker_id: `w${id}`, started_at: 100, ...extra });
const snap = (extra = {}) =>
  ({ session_id: "a", rev: 5, status: "active", round: 2, started_at: 100, updated_at: 160, steps: [], ...extra });
const running = snap({
  steps: [
    step(1, "dev", 1, "done"), step(2, "qc", 1, "failed", { defects: 2 }),
    step(3, "dev", 2, "done"), step(4, "qc", 2, "running"), step(5, "qc", 2, "running", { worker_id: null }),
  ],
});

test("bỏ rev cũ hơn, nhận rev mới hơn hoặc phiên mới", () => {
  const prev = snap();
  assert.equal(m.mergeSnapshot(prev, snap({ rev: 4 })), prev);
  assert.equal(m.mergeSnapshot(prev, snap({ rev: 6 })).rev, 6);
  assert.equal(m.mergeSnapshot(prev, snap({ session_id: "b", rev: 1 })).session_id, "b");
  assert.equal(m.mergeSnapshot(null, prev), prev);
});

test("KPI: worker sống, tổng lỗi và lỗi còn mở", () => {
  assert.equal(m.activeWorkers(running), 2);
  assert.equal(m.totalDefects(running), 2);
  assert.equal(m.openDefects(running), 2);
  const passed = snap({ steps: [...running.steps.slice(0, 3), step(4, "qc", 2, "done")] });
  assert.equal(m.openDefects(passed), 0);
  assert.equal(m.totalDefects(passed), 2);
});

test("gom vòng Dev ↔ QC", () => {
  assert.deepEqual(m.rounds(running).map((r) => [r.round, r.state, r.defects, r.stage]),
    [[1, "defects", 2, undefined], [2, "running", 0, "qc"]]);
  assert.equal(m.stageSteps(running, "dev", 1).length, 1);
});

test("trạng thái bốn tầng và đường nối", () => {
  const now = m.stageSummary(running, 2).map((s) => s.status);
  assert.deepEqual(now, ["done", "done", "running", "pending"]);
  assert.deepEqual(m.edgeStates(now), ["done", "flow", "idle"]);
  assert.deepEqual(m.stageSummary(running, 1).map((s) => s.status), ["done", "done", "failed", "pending"]);
  assert.deepEqual(m.stageSummary(snap(), 1).map((s) => s.status), ["pending", "pending", "pending", "pending"]);
});

test("đồng hồ dừng ở updated_at khi đã xong", () => {
  assert.equal(m.elapsed(snap(), 505), 405);
  assert.equal(m.elapsed(snap({ status: "done" }), 505), 60);
});
