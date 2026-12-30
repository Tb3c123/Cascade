import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

// Hook chỉ dùng useState: thay React bằng bản giả để gọi thẳng, không cần render.
const fakeReact = {
  name: "fake-react",
  setup(b) {
    b.onResolve({ filter: /^react$/ }, () => ({ path: "react", namespace: "fake" }));
    b.onLoad({ filter: /.*/, namespace: "fake" }, () => ({ contents: "export const useState = (v) => [v, () => {}];" }));
  },
};
const load = async (path) => {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node", plugins: [fakeReact], jsx: "automatic", external: ["react/jsx-runtime"] });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
};
const { useFactoryAction } = await load("../src/factory/useFactoryAction.ts");

const run = async (action, busy = false) => {
  const sent = [];
  globalThis.fetch = async () => new Response("null", { headers: { "content-type": "application/json" } });
  const chat = { current: { busy, onContinue: async (text) => sent.push(text) > 0, onStopRun: () => {} } };
  await useFactoryAction({ thread_id: "t", session_id: "s", steps: [] }, chat, () => {}).act(action);
  return sent;
};

test("duyệt, thêm vòng, nhận kèm lỗi và chốt Deliver đều gửi tin cho Lead chạy tiếp", async () => {
  assert.equal((await run("approve")).length, 1);
  assert.equal((await run("extend")).length, 1);
  assert.match((await run("accept"))[0], /tầng Deliver/);
  assert.match((await run("deliver"))[0], /commit → push/);
  assert.equal((await run("abort")).length, 0);
  assert.equal((await run("deliver", true)).length, 0);
});
