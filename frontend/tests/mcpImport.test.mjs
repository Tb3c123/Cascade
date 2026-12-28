import assert from "node:assert/strict";
import { test } from "node:test";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";

const load = async (path) => {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
};
const { initialPicks, setPick, chosenItems, picksError } = await load("../src/mcp/importModel.ts");

const preview = {
  ready: [{ key: "linear", id: "linear" }],
  skipped: [
    { key: "context7", suggested_id: "context7-custom", reason: "trùng", can_rename: true },
    { key: "old", suggested_id: "old", reason: "sse", can_rename: false },
  ],
};

test("chọn sẵn mục sẵn sàng; mục trùng mã phải tự tick mới nhập", () => {
  const picks = initialPicks(preview);
  assert.deepEqual(chosenItems(picks), [{ key: "linear", id: "linear" }]);
  assert.equal(picks.some((p) => p.key === "old"), false);
  const renamed = setPick(picks, "context7", { on: true });
  assert.deepEqual(chosenItems(renamed)[1], { key: "context7", id: "context7-custom" });
});

test("chặn mã sai dạng và mã trùng nhau trước khi gửi", () => {
  assert.equal(picksError([{ key: "a", id: "ok_id" }]), "");
  assert.match(picksError([{ key: "a", id: "Sai Mã" }]), /a-z/);
  assert.match(picksError([{ key: "a", id: "same" }, { key: "b", id: "same" }]), /cùng mã/);
});
