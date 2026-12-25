import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

async function load(path) {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
}
const w = await load("../src/chat/workerRuns.ts");
const r = await load("../src/auth/recoveryCode.ts");

const event = { message_id: "m", worker_id: "w1", cli: "claude", role: "dev" };

test("phase cancelled đổi trạng thái worker và giữ nội dung đã có", () => {
  let map = w.updateWorkers({}, { ...event, phase: "token", text: "dở dang" });
  map = w.updateWorkers(map, { ...event, phase: "cancelled" });
  assert.equal(map.m[0].status, "cancelled");
  assert.equal(map.m[0].text, "dở dang");
});

test("nội dung đã lưu giữ được worker cancelled", () => {
  const worker = { worker_id: "w1", cli: "codex", role: "qa", status: "cancelled", thinking: "", text: "" };
  const { workers } = w.extractWorkers(`A[CASCADE_WORKERS]${JSON.stringify([worker])}[/CASCADE_WORKERS]`);
  assert.equal(workers[0].status, "cancelled");
});

test("bấm Dừng chỉ đổi worker đang chạy của đúng tin nhắn", () => {
  const map = { m: [{ status: "running" }, { status: "done" }], n: [{ status: "running" }] };
  const next = w.cancelWorkers(map, "m");
  assert.deepEqual(next.m.map((x) => x.status), ["cancelled", "done"]);
  assert.equal(next.n[0].status, "running");
  assert.equal(w.cancelWorkers(map, "khác"), map);
});

test("tin cha đã kết thúc: worker running hiện thành cancelled", () => {
  const workers = [{ status: "running" }, { status: "done" }, { status: "error" }];
  for (const status of ["complete", "cancelled", "failed", "error"]) {
    const next = w.normalizeSettledWorkers(workers, status);
    assert.deepEqual(next.map((x) => x.status), ["cancelled", "done", "error"], status);
  }
  assert.equal(workers[0].status, "running");
});

test("tin cha còn chạy: giữ nguyên worker running", () => {
  const workers = [{ status: "running" }];
  for (const status of ["pending", "streaming", "running"]) {
    assert.equal(w.normalizeSettledWorkers(workers, status), workers, status);
  }
  assert.equal(w.normalizeSettledWorkers(workers, "complete", true), workers);
});

test("đọc mã từ tệp khôi phục đã tạo", () => {
  const codes = ["ABCD-EFGH-JKLM", "NPQR-STUV-2345"];
  const text = r.recoveryFileText(codes);
  assert.equal(r.extractRecoveryCode(text), codes[0]);
  assert.deepEqual(r.extractRecoveryCodes(text), codes);
  assert.equal(r.extractRecoveryCode("  abcd-efgh-jklm\n"), codes[0]);
});

test("tệp không có mã hợp lệ thì trả null", () => {
  assert.equal(r.extractRecoveryCode("Cascade-Recovery-Key"), null);
  assert.equal(r.extractRecoveryCode("ABCD-EFGH-JKL0 và ABCD-EFGH-JKLM-NPQR"), null);
});
