import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

async function load(path) {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
}
const rules = await load("../src/teams/agents/agentRules.ts");
const mention = await load("../src/teams/issues/mention.ts");
const local = (extra) => ({ execution_mode: "auto", auto_claim: true, daily_limit: 20, ...extra });
const agent = (id, name, extra = {}) => ({ id, name, role: "dev", enabled: true, ...extra });

test("auto_claim ép auto/turbo về edit, giữ plan/edit và không đụng khi tắt", () => {
  const mode = (m, auto_claim = true) => rules.applyAutoClaim(local({ execution_mode: m, auto_claim })).execution_mode;
  assert.deepEqual(["auto", "turbo", "plan", "edit"].map((m) => mode(m)), ["edit", "edit", "plan", "edit"]);
  assert.equal(mode("turbo", false), "turbo");
  assert.equal(rules.modeLocked("auto", true), true);
  assert.equal(rules.modeLocked("auto", false), false);
});

test("daily_limit clamp 1..100, thiếu thì mặc định 20", () => {
  assert.deepEqual([-5, 1, 55.4, 100, 500].map(rules.clampDailyLimit), [1, 1, 55, 100, 100]);
  assert.deepEqual([0, Number.NaN, undefined].map(rules.clampDailyLimit), [20, 20, 20]);
  const old = rules.applyAutoClaim({ execution_mode: "auto" });
  assert.deepEqual([old.auto_claim, old.daily_limit, old.execution_mode], [false, 20, "auto"]);
});

test("mentionQuery chỉ nhận @ đầu từ", () => {
  assert.equal(mention.mentionQuery("@"), "");
  assert.equal(mention.mentionQuery("nhờ @De"), "De");
  assert.equal(mention.mentionQuery("a@b.com"), null);
  assert.equal(mention.mentionQuery("@Dev xong"), null);
});

test("gợi ý lọc theo từ khóa, bỏ Agent tắt, tối đa 2 không trùng", () => {
  const agents = [agent("1", "Dev Core"), agent("2", "Review"), agent("3", "Devops"), agent("4", "Dev tắt", { enabled: false })];
  const ids = (q, picked) => mention.suggestAgents(agents, q, picked).map((a) => a.id);
  assert.deepEqual(ids("DEVO", []), ["3"]);
  assert.deepEqual(ids("", ["1"]), ["2", "3"]);
  assert.deepEqual(ids("", ["1", "2"]), []);
  assert.deepEqual(mention.addMention(["1"], "1"), ["1"]);
  assert.deepEqual(mention.addMention(["1"], "2"), ["1", "2"]);
  assert.deepEqual(mention.addMention(["1", "2"], "3"), ["1", "2"]);
});

test("insertMention thay từ khóa hoặc chèn tại con trỏ", () => {
  assert.equal(mention.insertMention("nhờ @De", 7, "Dev Core"), "nhờ @Dev Core ");
  assert.equal(mention.insertMention("xem", 3, "Review"), "xem @Review ");
  assert.equal(mention.insertMention("@R sửa lỗi", 2, "Review"), "@Review sửa lỗi");
});
