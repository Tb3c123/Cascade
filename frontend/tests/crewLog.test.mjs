import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/overview/crew/crewLog.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { KIND_LABEL, seatActivity, sortSeats, vnClock } = await import(
  `data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`
);

const member = (name, state, thinking_summary = "") => ({ id: name, name, state, thinking_summary });
const unix = (...utc) => Date.UTC(...utc) / 1000;

test("đổi Unix giây sang HH:MM:SS giờ Việt Nam (UTC+7)", () => {
  assert.equal(vnClock(unix(2026, 11, 25, 6, 41, 12)), "13:41:12");
  assert.equal(vnClock(unix(2026, 11, 25, 17, 0, 5)), "00:00:05");
  assert.equal(vnClock(unix(2027, 0, 1, 0, 0, 0)), "07:00:00");
});

test("đủ nhãn tiếng Việt cho 6 loại tin", () => {
  assert.deepEqual(KIND_LABEL, {
    assign: "Giao việc", handoff: "Bàn giao", bugfix: "Sửa lỗi",
    escalate: "Leo thang", thinking: "Suy nghĩ", done: "Hoàn tất",
  });
});

test("ghế working lên đầu, giữ thứ tự còn lại và không sửa mảng gốc", () => {
  const team = [member("A", "done"), member("B", "working"), member("C", "standby"), member("D", "working")];
  assert.deepEqual(sortSeats(team, true).map((m) => m.name), ["B", "D", "A", "C"]);
  assert.deepEqual(sortSeats(team, false).map((m) => m.name), ["A", "B", "C", "D"]);
  assert.deepEqual(team.map((m) => m.name), ["A", "B", "C", "D"]);
});

test("dòng hoạt động: ưu tiên tóm tắt, không có thì theo trạng thái", () => {
  assert.equal(seatActivity(member("A", "working", "[tool: edit] a.rs"), true), "[tool: edit] a.rs");
  assert.equal(seatActivity(member("A", "working"), true), "Đang chạy…");
  assert.equal(seatActivity(member("A", "working"), false), "Chưa chạy");
  assert.equal(seatActivity(member("A", "standby"), true), "Đang chờ (0 token)");
  assert.equal(seatActivity(member("A", "done"), true), "Đã xong");
  assert.equal(seatActivity(member("A", "error"), true), "Gặp lỗi");
});
