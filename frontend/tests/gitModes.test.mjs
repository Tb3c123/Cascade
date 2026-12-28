import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { transform } from "esbuild";

const src = fs.readFileSync(new URL("../src/teams/gitModes.ts", import.meta.url), "utf8");
const { code } = await transform(src, { loader: "ts", format: "esm" });
const git = await import(`data:text/javascript,${encodeURIComponent(code)}`);

test("chế độ và các bước đổi qua lại không lệch", () => {
  for (const [mode] of git.PUSH_MODES) {
    const { push, pr } = git.stepsFromMode(mode);
    assert.equal(git.modeFromSteps(push, pr), mode);
  }
  assert.equal(git.modeFromSteps(false, true), "pr");
  assert.deepEqual(git.stepsFromMode("pr"), { push: true, pr: true });
  assert.equal(git.pushModeLabel("local"), "Chỉ lưu trên máy");
});
