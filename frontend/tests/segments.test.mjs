import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const load = async (path) => {
  const entry = fileURLToPath(new URL(`../src/${path}`, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
};
const { mergeSegments, segmentDividers, segmentMeta } = await load("chat/segmentModel.ts");
const { mergeLatest, prependOlder } = await load("chat/messagePaging.ts");

const seg = (id, start_seq, end_seq, reason = null) => ({ id, start_seq, end_seq, reason, started_at: 0, ended_at: null });
const msgs = (...seqs) => seqs.map((seq) => ({ id: `m${seq}`, seq }));
const marks = (segments, messages) => [...segmentDividers(segments, messages)].map(([id, d]) => [id, d.number, d.reason]);

test("mốc đứng trước tin đầu của chặng sau, lý do lấy từ chặng kế", () => {
  const segments = [seg(2, 3, 4, "heavy"), seg(1, 1, 2, "first"), seg(3, 5, null, "stale")];
  assert.deepEqual(marks(segments, msgs(1, 2, 3, 4, 5, 6)), [["m3", 1, "heavy"], ["m5", 2, "stale"]]);
});

test("không hiện mốc khi chưa có tin sau hoặc tin trước chưa tải", () => {
  const segments = [seg(1, 1, 2), seg(2, 3, null, "turns")];
  assert.deepEqual(marks(segments, msgs(1, 2)), []);
  assert.deepEqual(marks(segments, msgs(3, 4)), []);
  assert.deepEqual(marks(segments, msgs(2, 7)), [["m7", 1, "turns"]]);
  assert.deepEqual(marks(undefined, msgs(1)), []);
});

test("gộp chặng theo id và giữ khi tải trang mới", () => {
  assert.deepEqual(mergeSegments([seg(1, 1, null)], [seg(2, 3, null), seg(1, 1, 2)]).map((s) => [s.id, s.end_seq]), [[1, 2], [2, null]]);
  const state = { messages: msgs(3, 4), hasOlder: true, totalCount: 4, segments: [seg(2, 3, null)] };
  const page = (items, segments) => ({ items, has_older: false, total_count: 4, segments });
  assert.deepEqual(prependOlder(state, page(msgs(1, 2), [seg(1, 1, 2)])).segments.map((s) => s.id), [1, 2]);
  assert.deepEqual(mergeLatest(state, page(msgs(3, 4), undefined)).segments.map((s) => s.id), [2]);
});

test("meta_json hỏng không làm vỡ thẻ", () => {
  assert.deepEqual(segmentMeta('{"files":["a.rs",1],"commits":["abc"]}'), { files: ["a.rs"], commits: ["abc"] });
  for (const raw of [null, undefined, "", "{", "null", "[]", '{"files":"x"}']) assert.deepEqual(segmentMeta(raw), { files: [], commits: [] });
});

test("gỡ Wrap-up, giữ nút Nén /compact", () => {
  const src = (path) => new URL(`../src/${path}`, import.meta.url);
  const read = (path) => readFileSync(src(path), "utf8");
  assert.equal(existsSync(src("useWrapUp.ts")), false);
  assert.doesNotMatch(read("api/threads.ts"), /rolloverThread|\/rollover/);
  assert.match(read("chat/useCompact.ts"), /compactThread\(/);
  assert.match(read("topbar/ThreadContextPopover.tsx"), /p\.onCompact\?\.\(target\.cli\)/);
});
