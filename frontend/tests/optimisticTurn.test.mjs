import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/chat/optimisticTurn.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { optimisticTurn } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

const base = { thread_id: "t", run_id: "", cli: null, status: "pending", created_at: 1 };
const image = { id: "a1", filename: "anh.png", media_type: "image/png" };

test("tin nhắn tạm của người dùng mang ảnh đính kèm, tin trợ lý thì không", () => {
  const [user, ai] = optimisticTurn(base, "tmp", 4, "xem giúp", [image]);
  assert.deepEqual(user.attachments, [image]);
  assert.deepEqual([user.id, user.seq, ai.id, ai.seq], ["tmp-user", 5, "tmp", 6]);
  assert.equal("attachments" in ai, false);
});

test("không có tệp thì không gắn trường attachments", () => {
  for (const none of [undefined, []]) assert.equal("attachments" in optimisticTurn(base, "tmp", 0, "x", none)[0], false);
});
