import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { transform } from "esbuild";

async function load(path) {
  const src = fs.readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");
  const { code } = await transform(src, { loader: "ts", format: "esm" });
  return import(`data:text/javascript,${encodeURIComponent(code)}`);
}
const { mergeThreads, upsertRow } = await load("sidebar/threadList.ts");
const { STATUS, kindLabel, vnDeadline } = await load("storage/lifecycleModel.ts");
const { oracleNotice, oracleText } = await load("shared/oracle.ts");

const row = (id, kind, extra = {}) => ({ id, kind, ...extra });
const ids = (rows) => rows.map((t) => t.id);

test("Sidebar cá nhân giữ personal, schedule, pinned và bỏ hội thoại Teams", () => {
  const items = [row("a", "personal"), row("b", "schedule"), row("c", "team_ping"), row("d", "team_issue")];
  const pinned = [row("a", "personal"), row("p", "personal"), row("t", "team_issue")];
  assert.deepEqual(ids(mergeThreads(items, pinned)), ["a", "b", "p"]);
  assert.deepEqual(ids(mergeThreads(items)), ["a", "b"]);
});

test("mở thread từ Teams không chèn vào Sidebar", () => {
  const old = [row("a", "personal")];
  assert.equal(upsertRow(old, row("c", "team_ping")), old);
  assert.equal(upsertRow(old, row("d", "team_issue")), old);
  assert.deepEqual(ids(upsertRow(old, row("b", "schedule"))), ["b", "a"]);
});

test("upsert không ghi đè ghim bằng dữ liệu cũ; chat tiếp nối nhận ghim", () => {
  const old = [row("a", "personal", { pinned_at: 5, has_active_run: true })];
  const [same] = upsertRow(old, row("a", "personal", { pinned_at: null }));
  assert.equal(same.pinned_at, 5);
  assert.equal(same.has_active_run, true);
  const next = upsertRow(old, row("n", "personal", { pinned_at: 9, parent_thread_id: "a" }));
  assert.deepEqual(next.map((t) => t.pinned_at), [9, null]);
});

test("nhãn trạng thái, loại phiên và giờ Việt Nam", () => {
  assert.deepEqual(Object.keys(STATUS), ["protected_oracle", "frozen", "scheduled", "active"]);
  assert.equal(STATUS.scheduled.label, "Dự kiến dọn");
  assert.equal(kindLabel("team_ping"), "Teams ping");
  assert.equal(kindLabel("unknown"), "Không rõ");
  assert.equal(vnDeadline(null), "—");
  assert.equal(vnDeadline(Date.UTC(2026, 11, 28, 17, 5) / 1000), "00:05 29/12");
});

test("lỗi protected_oracle hiện câu tiếng Việt", () => {
  const msg = "protected_oracle: Không thể xóa dữ liệu thuộc OracleAgent.";
  assert.equal(oracleNotice(new Error(msg)), "🛡️ Đã chặn xóa. Không thể xóa dữ liệu thuộc OracleAgent.");
  assert.equal(oracleText(`conflict: ${msg}`), "Không thể xóa dữ liệu thuộc OracleAgent.");
  assert.equal(oracleNotice(new Error("lỗi khác")), null);
});
