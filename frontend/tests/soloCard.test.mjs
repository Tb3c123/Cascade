import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/chat/widgets/SoloCard.tsx", import.meta.url));
const out = await build({
  entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node",
  jsx: "automatic", loader: { ".css": "empty" }, define: { "process.env.NODE_ENV": '"production"' },
});
const { extractSolo } = await import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);

test("tách thẻ SOLO và lấy số tệp", () => {
  assert.deepEqual(extractSolo('Xong.\n[CASCADE_SOLO]{"files":6}[/CASCADE_SOLO]'), { clean: "Xong.", soloFiles: 6 });
});

test("không có thẻ thì giữ nguyên nội dung", () => {
  assert.deepEqual(extractSolo("Xong."), { clean: "Xong.", soloFiles: 0 });
});

test("nhiều thẻ lấy số lớn nhất, thẻ hỏng chỉ bị ẩn", () => {
  const tag = (body) => `\n[CASCADE_SOLO]${body}[/CASCADE_SOLO]`;
  assert.deepEqual(extractSolo(`A${tag('{"files":3}')}${tag('{"files":5}')}`), { clean: "A", soloFiles: 5 });
  assert.deepEqual(extractSolo(`A${tag("hỏng")}`), { clean: "A", soloFiles: 0 });
});
