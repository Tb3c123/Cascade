import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/overview/crew/CrewUsageBar.tsx", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", jsx: "automatic", write: false, platform: "node" });
const { formatTokens } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

test("rút gọn số token theo K và M", () => {
  assert.equal(formatTokens(0), "0");
  assert.equal(formatTokens(850), "850");
  assert.equal(formatTokens(44200), "44K");
  assert.equal(formatTokens(999_600), "1.0M");
  assert.equal(formatTokens(1_280_000), "1.3M");
});
