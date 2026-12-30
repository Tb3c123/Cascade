import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const load = async (path) => {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({
    entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node", jsx: "automatic",
    loader: { ".css": "empty" }, external: ["react", "react/jsx-runtime", "react-dom/server", "marked", "dompurify", "highlight.js"],
  });
  // Gói ngoài phải trỏ thẳng tới tệp vì data: URL không tự phân giải được.
  const code = out.outputFiles[0].text.replace(/from "(react[^"]*|marked|dompurify|highlight\.js[^"]*)"/g, (_, name) => `from "${import.meta.resolve(name)}"`);
  return import(`data:text/javascript,${encodeURIComponent(code)}`);
};
const { inFactory, collectWorkers, sameWorkers } = await load("../src/factory/workers.ts");
const { PlanMilestones } = await load("../src/factory/PlanMilestones.tsx");
const { createElement } = await import("react");
const { renderToStaticMarkup } = await import("react-dom/server");

const worker = (id, extra = {}) => ({ worker_id: id, cli: "claude", role: "dev", status: "done", thinking: "", text: "", ...extra });
const factory = (status) => ({ status, started_at: 100, steps: [{ worker_id: "w1" }] });

test("thẻ worker rời chỉ ẩn khi thuộc phiên Factory", () => {
  assert.equal(inFactory(null, worker("w1"), 200), false, "chat thường giữ thẻ");
  assert.equal(inFactory(factory("done"), worker("w1"), 50), true, "trùng bước");
  for (const status of ["proposed", "active", "waiting_po"]) assert.equal(inFactory(factory(status), worker("w2"), 200), true);
  assert.equal(inFactory(factory("active"), worker("w2"), 50), false, "worker có trước phiên");
  assert.equal(inFactory(factory("done"), worker("w2"), 200), false, "phiên đã xong");
});

test("gom worker đã lưu và đang chạy, giữ ổn định khi không đổi", () => {
  const saved = `xong [CASCADE_WORKERS]${JSON.stringify([worker("w1")])}[/CASCADE_WORKERS]`;
  const messages = [
    { id: "a", role: "assistant", status: "done", content: saved, created_at: 1 },
    { id: "b", role: "assistant", status: "streaming", content: "", created_at: 2 },
  ];
  const live = { b: [worker("w2", { status: "running" })] };
  const skills = { b: [{ slug: "s", source: "kit", kind: "read", worker_id: "w2", at: 1 }] };
  const first = collectWorkers(messages, live, skills, "b");
  assert.deepEqual(Object.keys(first), ["w1", "w2"]);
  assert.equal(first.w2.skills.length, 1);
  assert.equal(sameWorkers(first, collectWorkers(messages, live, skills, "b")), true);
  const next = collectWorkers(messages, { b: [worker("w2", { status: "running", text: "mới" })] }, skills, "b");
  assert.equal(sameWorkers(first, next), false);
});

test("dải mục tiêu: ba trạng thái mốc, khóa theo locked_at", () => {
  const stone = (id, status, extra = {}) => ({ id, title: `Mốc ${id}`, stage: "dev", acceptance: "đạt", status, ...extra });
  const plan = { goal: "Giao bản mới", milestones: [stone("1", "done", { summary: "đã xác nhận" }), stone("2", "in_progress"), stone("3", "pending", { summary: "chưa hiện" })] };
  const html = (p) => renderToStaticMarkup(createElement(PlanMilestones, { plan: p }));
  const locked = html({ ...plan, locked_at: 5 });
  for (const text of ["Đã khóa", "✓ M1", "● M2", "○ M3", "đã xác nhận", "Giao bản mới"]) assert.ok(locked.includes(text), text);
  assert.ok(!locked.includes("chưa hiện"));
  assert.ok(html(plan).includes("Chờ duyệt"));
});
