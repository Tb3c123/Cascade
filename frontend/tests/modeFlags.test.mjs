import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/shared/modeFlags.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const m = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

test("nhãn và số nút chế độ đổi theo từng CLI", () => {
  assert.deepEqual(m.modesForCli("agy").map((x) => x.label), ["Plan", "Accept edits", "Auto", "Skip perms"]);
  assert.deepEqual(m.modesForCli("claude").map((x) => x.label), ["Plan", "Accept edits", "Auto", "Bypass"]);
  assert.deepEqual(m.modesForCli("codex").map((x) => x.label), ["Read-only", "Workspace", "Full access"]);
  assert.deepEqual(m.modesForCli("auto").map((x) => x.label), ["Plan", "Edit", "Auto", "Turbo"]);
});

test("codex gộp turbo về auto (Full access) và mô tả đúng mạng/.git", () => {
  assert.equal(m.effectiveModeForCli("turbo", "codex"), "auto");
  assert.equal(m.effectiveModeForCli("turbo", "claude"), "turbo");
  assert.equal(m.effectiveModeForCli("edit", "codex"), "edit");
  assert.match(m.modeHint("edit", "codex"), /mạng/);
  assert.match(m.modeHint("edit", "codex"), /\.git/);
  assert.match(m.formatModeTooltip("plan", "codex"), /--sandbox read-only/);
  assert.match(m.formatModeTooltip("turbo", "claude"), /--dangerously-skip-permissions/);
});
