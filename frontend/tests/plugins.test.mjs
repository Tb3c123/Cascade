import assert from "node:assert/strict";
import { test } from "node:test";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";

const entry = fileURLToPath(new URL("../src/plugins/model.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false });
const m = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

const state = {
  enabled: true, supported: true, needs_reapprove: false, approved_hash: "h1", current_hash: "h1",
  required_inputs: ["A", "B"], set_inputs: ["A"],
};

test("SHA 7 ký tự và URL rút gọn", () => {
  assert.equal(m.shortSha("a1b2c3d4e5f6"), "a1b2c3d");
  assert.equal(m.shortUrl("https://github.com/obra/superpowers.git"), "github.com/obra/superpowers");
  assert.equal(m.validRepoUrl("https://github.com/o/r"), true);
  assert.equal(m.validRepoUrl("git@github.com:o/r"), false);
  assert.equal(m.validRepoUrl("https://github.com/o/r/tree/main"), false);
});

test("MCP của plugin không bao giờ có agy", () => {
  assert.deepEqual([...m.PLUGIN_MCP_CLIS], ["claude", "codex"]);
  assert.deepEqual(m.mcpClis(["agy", "codex", "claude"]), ["claude", "codex"]);
  assert.deepEqual(m.mcpClis(["agy"]), []);
});

test("trạng thái chờ duyệt lại được ưu tiên hơn bật/tắt", () => {
  assert.equal(m.mcpStateKind(state), "on");
  assert.equal(m.mcpStateKind({ ...state, needs_reapprove: true }), "reapprove");
  assert.equal(m.mcpStateKind({ ...state, enabled: false }), "off");
  assert.equal(m.mcpStateKind({ ...state, supported: false }), "unsupported");
  assert.equal(m.mcpStateKind(undefined), "off");
  assert.equal(m.isApproved(state), true);
  assert.equal(m.isApproved({ ...state, current_hash: "h2" }), false);
});

test("diff skill theo thứ tự thêm, xóa, đổi", () => {
  const rows = m.skillDiffRows({ skills_added: ["a"], skills_removed: ["b"], skills_changed: ["c"], mcp_changed: [] });
  assert.deepEqual(rows.map((r) => r.sign + r.name), ["+a", "-b", "~c"]);
});

test("slug trùng nhận gợi ý; slug lặp hoặc sai bị chặn", () => {
  const skills = [{ name: "a", slug: "a" }, { name: "b", slug: "b" }];
  assert.deepEqual(m.initialSlugs(skills, [{ name: "a", slug: "a", suggestion: "p-a" }]), { a: "p-a", b: "b" });
  assert.equal(m.initialSlugs(skills, [{ name: "b", slug: "b", suggested: "p-b" }]).b, "p-b");
  assert.equal(m.slugsValid({ a: "x", b: "y" }), true);
  assert.equal(m.slugsValid({ a: "x", b: "x" }), false);
  assert.equal(m.slugsValid({ a: "X y" }), false);
});

test("biến bắt buộc và manifest phẳng", () => {
  assert.deepEqual(m.missingInputs(state, {}), ["B"]);
  assert.deepEqual(m.missingInputs(state, { B: "v" }), []);
  assert.deepEqual(m.filledInputs({ A: "", B: "v" }), { B: "v" });
  assert.equal(m.normalizePlugin({ id: "p", name: "n" }).manifest.name, "n");
  assert.equal(m.normalizePlugin({ id: "p", manifest: { name: "n" } }).manifest.name, "n");
  assert.equal(m.normalizePlugin({ id: "p", mcp_states: [{ name: "docs", enabled: true }] }).mcp_states.docs.enabled, true);
});
