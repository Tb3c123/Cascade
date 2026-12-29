import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/context/model.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const m = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

const cat = (kind, tokens, counts = true) => ({ kind, label: kind, tokens, pct: null, counts });
const detail = (cli, patch = {}) => ({ cli, has_session: true, state: "idle", used: 100, breakdown: null, rotate: { setting: 0, limit: 1000, remaining: 900 }, ...patch });

test("% đã dùng và đoạn thanh không vượt 100%", () => {
  assert.equal(m.usedPct(199_000, 400_000), 50);
  assert.equal(m.usedPct(null, 400_000), null);
  assert.equal(m.usedPct(10, 0), null);
  assert.equal(m.usedPct(900, 400), 100);
  const bar = m.segments(300, 1000, { categories: [cat("messages", 200), cat("mcp_tools", 100), cat("free_space", 600, false), cat("autocompact_buffer", 100, false)] });
  assert.deepEqual(bar.map((s) => [s.tone, s.pct]), [["chat", 20], ["mcp", 10], ["buffer", 10]]);
  assert.equal(m.segments(5000, 1000, null)[0].pct, 100);
  assert.deepEqual(m.segments(null, 1000, null), []);
});

test("nhóm màu theo kind", () => {
  const kinds = ["conversation", "system_tools", "system_prompt", "skills", "memory_files", "mcp", "free"];
  assert.deepEqual(kinds.map(m.toneOf), ["chat", "tools", "prompt", "extra", "extra", "mcp", "free"]);
});

test("ngưỡng xoay: nhãn, lựa chọn và mức cảnh báo", () => {
  assert.equal(m.thresholdLabel(0), "Tự động");
  assert.equal(m.thresholdLabel(0, 250_000), "Tự động (250K)");
  assert.equal(m.thresholdLabel(140_000, 250_000), "140K");
  assert.equal(m.shortTokens(1_000_000), "1M");
  assert.deepEqual(m.thresholdOptions(0), [0, 100_000, 140_000, 200_000, 250_000, 400_000]);
  assert.ok(m.thresholdOptions(300_000).includes(300_000));
  const level = (used) => m.ctxLevel(detail("claude", { used }));
  assert.deepEqual([null, 849, 850, 1000].map(level), ["none", "ok", "warn", "danger"]);
});

test("luôn xếp Claude, agy, Codex", () => {
  assert.deepEqual(m.orderClis(["codex", "claude", "agy"].map((c) => detail(c))).map((d) => d.cli), ["claude", "agy", "codex"]);
});

test("chỉ đo nền khi Claude có phiên, rảnh và chưa đo thật", () => {
  assert.equal(m.needsMeasure(detail("claude")), true);
  assert.equal(m.needsMeasure(detail("claude", { breakdown: { source: "measured" } })), false);
  assert.equal(m.needsMeasure(detail("claude", { has_session: false })), false);
  assert.equal(m.needsMeasure(detail("claude", { state: "running" })), false);
  assert.equal(m.needsMeasure(detail("agy")), false);
  assert.equal(m.sourceLabel(detail("claude", { breakdown: { source: "measured" } })), "Đo thật từ /context");
  assert.equal(m.sourceLabel(detail("codex")), "Tổng đo thật · Phần nền ước lượng");
});

test("nút nằm ở đáy ô soạn, popover cũ đã gỡ", () => {
  const read = (path) => readFileSync(new URL(`../src/${path}`, import.meta.url), "utf8");
  assert.match(read("composer/Composer.tsx"), /<ContextButton \{\.\.\.p\.context\} \/>/);
  assert.doesNotMatch(read("topbar/ThreadContextBar.tsx"), /ThreadContextPopover/);
});
