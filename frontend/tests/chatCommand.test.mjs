import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/teams/chatCommand.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { parseCommand, matchCommandMenu, commandIssue } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
const names = (text) => matchCommandMenu(text)?.map((c) => c.name) ?? null;

test("parseCommand nhận /viec, /việc, /task", () => {
  assert.deepEqual(parseCommand("/viec Sửa nút lọc"), { args: "Sửa nút lọc" });
  assert.deepEqual(parseCommand("/việc Sửa nút lọc"), { args: "Sửa nút lọc" });
  assert.deepEqual(parseCommand("/việc".normalize("NFD")), { args: "" });
  assert.deepEqual(parseCommand("/Task\nTiêu đề\nMô tả"), { args: "Tiêu đề\nMô tả" });
});

test("parseCommand không nhầm đường dẫn, link và lệnh khác", () => {
  for (const text of ["/mnt/disk1", "/task/12", "/viecx a", "/vie c", "https://x.example/viec", "xem /viec", "/help", "/"]) {
    assert.equal(parseCommand(text), null, text);
  }
});

test("matchCommandMenu chỉ mở khi đầu dòng mới có /chữ", () => {
  assert.deepEqual(names("/"), ["/viec", "/task"]);
  assert.deepEqual(names("/vi"), ["/viec"]);
  assert.deepEqual(names("/việ"), ["/viec"]);
  assert.deepEqual(names("/t"), ["/task"]);
  for (const text of ["", "/viec ", "/mnt/disk1", "/mnt", "https://x", "a /v", "dòng\n/v"]) assert.equal(names(text), null, text);
});

test("commandIssue tách tiêu đề, mô tả, bỏ @máy và chép tin gốc", () => {
  const draft = commandIssue("@An Sửa lỗi\nchi tiết cho @Anh", "An", { sender_name: "Bình", body: "dòng 1\ndòng 2" });
  assert.equal(draft.title, "Sửa lỗi");
  assert.equal(draft.description, "chi tiết cho @Anh\n\nTừ tin của Bình:\n> dòng 1\n> dòng 2");
  assert.equal(commandIssue("@M.1 (x)", "M.1 (x)").title, "");
  const long = commandIssue("a".repeat(400));
  assert.equal(long.title.length, 300);
  assert.equal(long.description.length, 400);
});
