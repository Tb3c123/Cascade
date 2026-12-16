import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { transform } from "esbuild";

const src = fs.readFileSync(new URL("../src/shared/vnTime.ts", import.meta.url), "utf8");
const { code } = await transform(src, { loader: "ts", format: "esm" });
const { formatVnReset } = await import(`data:text/javascript,${encodeURIComponent(code)}`);
const now = Date.UTC(2026, 11, 16, 6);

test("đổi UTC sang giờ VN cho cả 3 kiểu", () => {
  assert.equal(formatVnReset("Dec 16, 6:50am (UTC)", now), "13:50 16/12");
  assert.equal(formatVnReset("Dec 19, 8pm (UTC)", now), "03:00 20/12");
  assert.equal(formatVnReset("Jan 1, 12am (UTC)", now), "07:00 01/01");
  assert.equal(formatVnReset("2026-12-17T13:41:21Z", now), "20:41 17/12");
  assert.equal(formatVnReset(String(Date.UTC(2026, 11, 16, 17, 30) / 1000), now), "00:30 17/12");
  assert.equal(formatVnReset("soon", now), "soon");
  assert.equal(formatVnReset("2026-12-17T13:41:21", now), "2026-12-17T13:41:21");
});
