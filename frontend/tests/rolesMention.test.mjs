import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const load = async (path) => {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
};
const { filterRoles, mergeOptions, roleHandle } = await load("../src/composer/roleMention.ts");
const { utf8Bytes, groupByStage, draftError, emptyDraft, toBody, canReset, canDelete } = await load("../src/settings/roles/model.ts");

const role = (id, extra) => ({ id, name: id, aliases: [], stage: "dev", enabled: true, builtin: true, source: "builtin", ...extra });
const roles = [
  role("dev-architect", { name: "Kiến trúc sư", aliases: ["arch"], stage: "plan" }),
  role("dev-backend", { aliases: ["be"] }),
  role("dev-qa", { stage: "qc", enabled: false }),
];

test("lọc @vai theo id, bí danh, tên; bỏ vai đang tắt", () => {
  const ids = (q) => filterRoles(roles, q).map((r) => r.id);
  assert.deepEqual(ids(""), ["dev-architect", "dev-backend"]);
  assert.deepEqual(ids("ARCH"), ["dev-architect"]);
  assert.deepEqual(ids("kiến"), ["dev-architect"]);
  assert.deepEqual(ids("be"), ["dev-backend"]);
  assert.deepEqual(ids("qa"), []);
  assert.equal(roleHandle(roles[0]), "arch");
  assert.equal(roleHandle(roles[2]), "dev-qa");
});

test("danh sách gộp: vai đứng trước tệp", () => {
  const merged = mergeOptions(roles, [{ path: "backend/", is_dir: true }], "back");
  assert.deepEqual(merged.map((o) => o.kind), ["role", "file"]);
});

test("đếm byte UTF-8 và chặn prompt quá 4096 B", () => {
  assert.equal(utf8Bytes("abc"), 3);
  assert.equal(utf8Bytes("ệ"), 3);
  assert.equal(utf8Bytes("🎭"), 4);
  const draft = { ...emptyDraft(), id: "moi", name: "Mới" };
  assert.equal(draftError({ ...draft, prompt: "a".repeat(4096) }, roles, true, 4096), "");
  assert.match(draftError({ ...draft, prompt: `${"a".repeat(4094)}ệ` }, roles, true, 4096), /vượt trần/);
  assert.match(draftError({ ...draft, id: "Sai ID" }, roles, true, 4096), /ID chỉ gồm/);
  assert.match(draftError({ ...draft, id: "dev-qa" }, roles, true, 4096), /đã tồn tại/);
});

test("gom đủ 4 tầng theo thứ tự, kể cả tầng trống", () => {
  const groups = groupByStage(roles).map(([stage, list]) => [stage, list.length]);
  assert.deepEqual(groups, [["plan", 1], ["dev", 1], ["qc", 1], ["deliver", 0]]);
});

test("thân yêu cầu lưu và quyền đặt lại, xóa theo phạm vi", () => {
  const body = toBody({ ...emptyDraft(), id: "x", name: " X ", aliases: "@a, b, a", skills: "s1, ,s2" });
  assert.deepEqual([body.name, body.aliases, body.skills, "id" in body], ["X", ["a", "b"], ["s1", "s2"], false]);
  assert.equal(canReset(role("m", { source: "global" }), ""), true);
  assert.equal(canReset(role("m", { source: "global" }), "ws1"), false);
  assert.equal(canDelete(role("t", { builtin: false, source: "project" }), "ws1"), true);
  assert.equal(canDelete(role("t", { builtin: false, source: "global" }), "ws1"), false);
});
