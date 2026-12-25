import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/teams/roomTools.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const tools = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
const file = (path, is_dir = false) => ({ path, is_dir });

test("filterReports chỉ giữ .ai/*.html, ưu tiên REPORT- rồi PLAN-, bỏ trùng", () => {
  const items = [file(".ai", true), file(".ai/PLAN-a.html"), file(".ai/REPORT-b.html"), file(".ai/artifacts/x.html"),
    file(".ai/REPORT-b.html"), file(".ai/REVIEW.md"), file("docs/index.html"), file("mail.ai/x.html"), file(".ai/d.html", true)];
  assert.deepEqual(tools.filterReports(items), [".ai/REPORT-b.html", ".ai/PLAN-a.html", ".ai/artifacts/x.html"]);
});

test("reportTitle và shareLink", () => {
  assert.equal(tools.reportTitle(".ai/REPORT-teams.html"), "REPORT-teams");
  assert.equal(tools.shareLink("/r/abc", "https://host.example"), "https://host.example/r/abc");
  assert.equal(tools.shareLink("https://x.example/r/abc", "https://host.example"), "https://x.example/r/abc");
});

test("hasKanbanTask nhận đúng ID, không nhầm tiền tố", () => {
  const tasks = [{ title: "#12 Sửa lỗi" }];
  assert.equal(tools.hasKanbanTask(tasks, 12), true);
  assert.equal(tools.hasKanbanTask(tasks, 1), false);
  assert.equal(tools.kanbanTitle({ id: 12, title: "Sửa lỗi" }), "#12 Sửa lỗi");
  assert.equal(tools.kanbanTitle({ id: 1, title: "a".repeat(400) }).length, 300);
});

test("roomForWorkspace chọn phòng đầu tiên gắn Project", () => {
  const rooms = [{ key: "a" }, { key: "b", localWorkspaceId: "w1" }, { key: "c", localWorkspaceId: "w1" }];
  assert.equal(tools.roomForWorkspace(rooms, "w1").key, "b");
  assert.equal(tools.roomForWorkspace(rooms, "w2"), undefined);
});
