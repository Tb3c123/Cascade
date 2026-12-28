import assert from "node:assert/strict";
import { test } from "node:test";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";

const entry = fileURLToPath(new URL("../src/skills/text.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false });
const { filterSkills, skillCompatLabel, defaultSkillContent } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
const items = [
  { slug: "code-review", description: "Kiểm tra mã", compat: { valid: true, warnings: [], claude_only: [] } },
  { slug: "write-tests", description: "Viết kiểm thử", compat: { valid: false, warnings: ["Cấu trúc lạ"], claude_only: [] } },
];
test("lọc Skill theo slug và mô tả, không phân biệt hoa thường", () => {
  assert.deepEqual(filterSkills(items, "CODE").map((s) => s.slug), ["code-review"]);
  assert.deepEqual(filterSkills(items, "kiểm thử").map((s) => s.slug), ["write-tests"]);
  assert.equal(filterSkills(items, "   ").length, 2);
});
test("nhãn tương thích và mẫu SKILL.md dùng tiếng Việt", () => {
  assert.equal(skillCompatLabel(true), "Định dạng hợp lệ");
  assert.equal(skillCompatLabel(false), "Cảnh báo Claude-only");
  assert.match(defaultSkillContent("hello"), /name: hello/);
  assert.match(defaultSkillContent("hello"), /# hello/);
});
