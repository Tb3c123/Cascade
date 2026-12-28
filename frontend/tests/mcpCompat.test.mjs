import assert from "node:assert/strict";
import { test } from "node:test";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";

const entry = fileURLToPath(new URL("../src/mcp/compatModel.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false });
const m = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
const now = Date.UTC(2026, 11, 28, 13, 0);
const sec = (...a) => Date.UTC(...a) / 1000;
const probe = { ok: true, tools: Array(14).fill("t"), duration_ms: 900, tested_at: sec(2026, 11, 28, 7, 20), slow_codex: false };

test("giờ VN, thêm ngày khi không phải hôm nay", () => {
  assert.equal(m.vnProbeTime(probe.tested_at, now), "14:20");
  assert.equal(m.vnProbeTime(sec(2026, 11, 27, 16, 0), now), "23:00 27/12");
  assert.equal(m.vnProbeTime(sec(2026, 11, 27, 17, 5), now), "00:05");
});

test("trùng tên MCP ngoài theo CLI đang chọn; claude chỉ ghi 'có thể'", () => {
  const ext = [{ name: "github", clis: ["agy", "claude"] }];
  assert.equal(m.externalClash("github", ["agy", "claude"], ext).length, 2);
  assert.match(m.externalClash("github", ["claude"], ext)[0], /^Có thể trùng/);
  assert.deepEqual(m.externalClash("github", ["codex"], ext), []);
  assert.deepEqual(m.externalClash("linear", ["agy"], ext), []);
});

test("hai pill tách bạch", () => {
  assert.deepEqual(m.staticPill({ compat: { ok: true, warnings: [] } }, []), { tone: "ok", text: "Định dạng hợp lệ" });
  assert.equal(m.staticPill({}, []), null);
  assert.equal(m.staticPill({ env_error: true }, []).tone, "warn");
  assert.equal(m.probePill(null).text, "Chưa chạy thử");
  assert.equal(m.probePill(probe, now).text, "Server phản hồi · 14 tool · 14:20");
  assert.equal(m.probePill({ ...probe, slow_codex: true, duration_ms: 64200 }, now).text, "Lần thử mất 64s · codex có thể quá hạn");
  assert.equal(m.probePill({ ...probe, ok: false }, now).tone, "warn");
});

test("409 thì hỏi lại và chỉ gửi force khi đồng ý", async () => {
  const calls = [];
  const send = async (force) => {
    calls.push(force);
    if (!force) throw Object.assign(new Error("external_agy_conflict: trùng"), { status: 409 });
    return "ok";
  };
  assert.equal(await m.withForce(send, () => false), null);
  assert.deepEqual(calls, [undefined]);
  assert.equal(await m.withForce(send, () => true), "ok");
  assert.equal(calls.at(-1), true);
  await assert.rejects(m.withForce(async () => { throw new Error("khác"); }, () => true), /khác/);
  const other = async () => { throw Object.assign(new Error("mcp.json hỏng"), { status: 409 }); };
  await assert.rejects(m.withForce(other, () => true), /hỏng/);
});
