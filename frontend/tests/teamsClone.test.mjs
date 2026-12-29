import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { transform } from "esbuild";

const src = fs.readFileSync(new URL("../src/teams/cloneModel.ts", import.meta.url), "utf8");
const { code } = await transform(src, { loader: "ts", format: "esm" });
const m = await import(`data:text/javascript,${encodeURIComponent(code)}`);

const url = "https://github.com/to-chuc/du-an.git";
const job = (status) => ({ job_id: "j1", status, workspace_id: null, error: null, agent_configs: [], default_plan: false });
const view = (extra) => m.cloneView({ url, workspaceId: "", ...extra });

test("phân loại trạng thái clone", () => {
  assert.equal(view({ url: "  " }), "nogit");
  assert.equal(view({}), "ready");
  assert.equal(view({ job: job("cloning") }), "running");
  assert.equal(view({ job: job("linking"), workspaceId: "w1" }), "running");
  assert.equal(view({ job: job("done") }), "linked");
  assert.equal(view({ workspaceId: "w1", url: "" }), "linked");
  assert.equal(view({ conflict: true }), "conflict");
  assert.equal(view({ job: job("failed") }), "failed");
  assert.equal(view({ error: "lỗi" }), "failed");
  assert.equal(view({ job: job("cancelled") }), "ready");
  assert.equal(view({ job: job("running") }), "running");
  assert.equal(view({ job: job("error") }), "failed");
});

test("nhận diện 409 existing_repo, bỏ qua lỗi khác", () => {
  const err = { status: 409, code: "existing_repo", body: { code: "existing_repo", dir: "du-an", error: "Đã có thư mục" } };
  assert.deepEqual(m.existingRepo(err), { dir: "du-an", message: "Đã có thư mục" });
  assert.deepEqual(m.existingRepo({ status: 409, code: "existing_repo" }), { dir: "", message: "" });
  assert.equal(m.existingRepo({ status: 409, code: "conflict" }), null);
  assert.equal(m.existingRepo({ status: 400, code: "existing_repo" }), null);
  assert.equal(m.existingRepo(null), null);
});

test("nhãn Tin cậy / Hạn chế và trạng thái phiên", () => {
  assert.equal(m.trustLabel(false).text, "Tin cậy");
  assert.equal(m.trustLabel(true).text, "Hạn chế");
  assert.notEqual(m.trustLabel(true).tone, m.trustLabel(false).tone);
  assert.equal(m.threadState({ is_current: true, busy: true }), "Đang dùng · đang bận");
  assert.equal(m.threadState({ is_current: false, busy: false }), "Phiên cũ");
});

test("cảnh báo tệp cấu hình agent", () => {
  assert.equal(m.configWarning([]), "");
  assert.equal(m.configWarning(undefined), "");
  const text = m.configWarning([".mcp.json", "AGENTS.md"]);
  assert.match(text, /\.mcp\.json, AGENTS\.md/);
  assert.match(text, /chế độ Plan/);
});
