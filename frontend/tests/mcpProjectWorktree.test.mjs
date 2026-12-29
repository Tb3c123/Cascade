import assert from "node:assert/strict";
import { test } from "node:test";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";

const load = async (path) => {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
};
const p = await load("../src/mcp/projectModel.ts");
const w = await load("../src/topbar/worktreeModel.ts");
const item = (extra) => ({ global_enabled: true, override: null, locked: false, effective_claude: true, effective_codex: false, ...extra });

test("mode và nhãn theo ghi đè", () => {
  assert.deepEqual([null, true, false].map(p.modeOf), ["inherit", "enable", "disable"]);
  assert.equal(p.modeLabel("inherit", true), "Kế thừa (bật)");
  assert.equal(p.modeLabel("inherit", false), "Kế thừa (tắt)");
  assert.equal(p.modeLabel("enable", false), "Bật riêng");
  assert.equal(p.modeLabel("disable", true), "Tắt riêng");
});

test("đếm ghi đè bỏ mục khóa; hiệu lực theo CLI", () => {
  const items = [item({}), item({ override: false }), item({ override: true }), item({ override: true, locked: true })];
  assert.equal(p.countOverrides(items), 2);
  assert.deepEqual(p.effective(item({})), [{ cli: "Claude", on: true }, { cli: "Codex", on: false }]);
  assert.equal(p.enabledButIdle(item({ override: true, effective_claude: false })), true);
  assert.equal(p.enabledButIdle(item({ override: true })), false);
  assert.equal(p.enabledButIdle(item({ override: false, effective_claude: false })), false);
});

test("đọc lỗi 409 merge_conflict", () => {
  const body = { code: "merge_conflict", error: "Xung đột", files: ["a.rs"], base_ref: "main", pushed: true };
  assert.deepEqual(w.parseMergeConflict(body), { error: "Xung đột", files: ["a.rs"], base_ref: "main", pushed: true });
  assert.equal(w.parseMergeConflict({ code: "conflict", error: "khác" }), null);
  assert.equal(w.parseMergeConflict(null), null);
});

test("ẩn với chat Teams và lượt chạy cho máy khác", () => {
  assert.equal(w.isTeamThread({ kind: "personal" }), false);
  for (const t of [{ kind: "team_issue" }, { kind: "team_ping" }, { kind: "personal", is_remote_run: true }, undefined])
    assert.equal(w.isTeamThread(t), true);
});

test("buildRebasePrompt: chưa push thì rebase, đã push thì merge", () => {
  const args = { branch: "cascade/x", baseRef: "main", files: ["a.rs", "b.ts"], pushed: false };
  const rebase = w.buildRebasePrompt(args);
  assert.match(rebase, /git rebase main/);
  assert.match(rebase, /- a\.rs\n- b\.ts/);
  assert.doesNotMatch(rebase, /git merge/);
  const merge = w.buildRebasePrompt({ ...args, pushed: true });
  assert.match(merge, /git merge main/);
  assert.match(merge, /không force push/);
  assert.doesNotMatch(merge, /git rebase/);
  assert.match(w.buildRebasePrompt({ ...args, files: [] }), /git status/);
});

test("worktree nền: trạng thái, bước hiện tại và trạng thái 3 bước", () => {
  assert.deepEqual([undefined, null, "preparing", "failed"].map(w.worktreeStateOf), ["ready", "ready", "preparing", "failed"]);
  assert.deepEqual(["", "branch", "share", "ready"].map((s) => w.worktreeProgressStep("preparing", s)), [0, 0, 1, 2]);
  assert.equal(w.worktreeProgressStep("ready", ""), 2);
  assert.equal(w.worktreeProgressStep("failed", "share"), 1);
  const row = (current, state) => [0, 1, 2].map((i) => w.worktreeStepStatus(i, current, state));
  assert.deepEqual(row(1, "preparing"), ["done", "active", "todo"]);
  assert.deepEqual(row(1, "failed"), ["done", "error", "todo"]);
  assert.deepEqual(row(2, "ready"), ["done", "done", "done"]);
});

test("nhãn 3 bước và tin xếp hàng chỉ giữ tin người dùng", async () => {
  const { worktreeVi } = await load("../src/topbar/worktreeText.ts");
  const { keepQueued } = await load("../src/chat/optimisticTurn.ts");
  assert.deepEqual(worktreeVi.steps, ["Tạo nhánh", "Nối tệp", "Sẵn sàng"]);
  const rows = [{ id: "a" }, { id: "t-user", status: "pending" }, { id: "t", status: "pending" }];
  assert.deepEqual(keepQueued(rows, "t"), [{ id: "a" }, { id: "t-user", status: "done" }]);
});
