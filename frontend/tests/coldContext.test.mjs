import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { transform } from "esbuild";

const src = fs.readFileSync(new URL("../src/composer/coldContext.ts", import.meta.url), "utf8");
const { code } = await transform(src, { loader: "ts", format: "esm" });
const { coldContext } = await import(`data:text/javascript,${encodeURIComponent(code)}`);
const at = 1_000_000;

test("chỉ nhắc khi ngữ cảnh lớn và đã nghỉ trên 1 giờ", () => {
  assert.deepEqual(coldContext({ cli: "claude", ctx_tokens: 332_074, updated_at: at - 5 * 3600 }, at), { tokens: 332_074, rest: "5 giờ" });
  assert.equal(coldContext({ cli: "claude", ctx_tokens: 332_074, updated_at: at - 50 * 3600 }, at).rest, "2 ngày");
  assert.equal(coldContext({ cli: "claude", ctx_tokens: 332_074, updated_at: at - 3599 }, at), null);
  assert.equal(coldContext({ cli: "claude", ctx_tokens: 99_999, updated_at: 0 }, at), null);
});

test("CLI không đo được ngữ cảnh hoặc không có cache 1 giờ thì không nhắc", () => {
  assert.equal(coldContext({ cli: "claude", ctx_tokens: null, updated_at: 0 }, at), null);
  assert.equal(coldContext({ cli: "codex", ctx_tokens: 332_074, updated_at: 0 }, at), null);
  assert.equal(coldContext(undefined, at), null);
});
