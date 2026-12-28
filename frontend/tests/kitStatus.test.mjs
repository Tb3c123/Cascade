import assert from "node:assert/strict";
import test from "node:test";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";

const entry = fileURLToPath(new URL("../src/kit/text.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { formatKitTime, kitStateLabel } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

test("kit hiển thị nhãn thân thiện cho đủ tám trạng thái", () => {
  assert.deepEqual(Object.keys(kitStateLabel), ["ok", "checking", "waiting_idle", "local_edits", "diverged", "offline", "local_only", "error"]);
  assert.equal(kitStateLabel.ok, "Mới nhất");
  assert.equal(kitStateLabel.waiting_idle, "Chờ rảnh để cập nhật");
  assert.equal(kitStateLabel.local_edits, "Có tệp sửa tay");
});

test("giờ kit dùng múi giờ Việt Nam, giá trị trống có nhãn rõ", () => {
  assert.equal(formatKitTime(null), "Chưa có");
  assert.equal(formatKitTime(0), "Chưa có");
  assert.equal(formatKitTime(1766898000), "12:00 28-12");
});
