import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/settings/staleModels.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { findStale, suggestModel } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

const m = (id) => ({ id, label: id, pool: "x", heavy: false, efforts: ["low", "medium", "high"] });
const models = {
  fetched_at: 1,
  agy: [m("gemini-4-neon"), m("claude-opus-5-6"), m("claude-opus-5-5")],
  claude: [m("opus"), m("claude-opus-5-6")],
  codex: [m("gpt-6-luna"), m("gpt-5.6-luna")],
};

test("đề xuất bản mới nhất cùng dòng, không có dòng thì model đầu cùng hãng", () => {
  assert.equal(suggestModel(models.codex, "gpt-5-luna"), "gpt-6-luna");
  assert.equal(suggestModel(models.codex, "gpt-6.2-astra"), "gpt-6-luna");
  assert.equal(suggestModel(models.agy, "claude-opus-4-8"), "claude-opus-5-6");
  assert.equal(suggestModel([], "x"), null);
});

test("chỉ báo tầng trỏ vào model đã bị bỏ; id agy có đuôi mức vẫn khớp", () => {
  const t = (model) => ({ model, effort: "medium" });
  const draft = { tier_map: {
    deep: { agy: t("gemini-4-neon-high"), claude: t("opus"), codex: t("gpt-6.2-astra") },
    light: { agy: t("gemini-4-neon"), claude: t("claude-opus-5-6"), codex: t("gpt-6-luna") },
  } };
  assert.deepEqual(findStale(draft, models), [{ tier: "deep", cli: "codex", model: "gpt-6.2-astra", suggest: "gpt-6-luna" }]);
  assert.deepEqual(findStale(draft, { ...models, codex: [] }), [], "danh mục rỗng thì không báo");
});
