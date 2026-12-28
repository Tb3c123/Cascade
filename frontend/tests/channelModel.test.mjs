import assert from "node:assert/strict";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const load = async (path) => {
  const entry = fileURLToPath(new URL(path, import.meta.url));
  const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
  return import(`data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`);
};
const { channelLabel, defaultChannelId, visibleChannels, pingsByChannel } = await load("../src/teams/channelModel.ts");
const { applyRoomEvent } = await load("../src/teams/roomEvents.ts");

const channel = (id, extra) => ({ id, room_id: "rm_1", name: id, created_at: 1, ...extra });
const ping = (channel_id, ping_status = "sent") => ({ id: `${channel_id}-${ping_status}`, channel_id, ping_status });
const ids = (list) => list.map((c) => c.id);

test("channelLabel chỉ thêm đúng một dấu #", () => {
  for (const name of ["ui-ux", "#ui-ux", "# ui-ux", "## #ui-ux", "  #ui-ux "]) assert.equal(channelLabel(name), "# ui-ux", name);
  assert.equal(channelLabel("c# và .net"), "# c# và .net");
});

test("visibleChannels ẩn kênh lưu trữ, trừ khi còn ping chưa trả lời", () => {
  const list = [channel("chung"), channel("cu", { archived_at: 5 }), channel("bugs", { archived_at: null })];
  assert.deepEqual(ids(visibleChannels(list, [])), ["chung", "bugs"]);
  assert.deepEqual(ids(visibleChannels(list, [ping("cu", "acked")])), ["chung", "cu", "bugs"]);
  assert.deepEqual(ids(visibleChannels(list, [ping("cu", "replied"), ping("bugs")])), ["chung", "bugs"]);
});

test("pingsByChannel đếm theo kênh; kênh mặc định là kênh đầu", () => {
  assert.deepEqual(pingsByChannel([ping("a"), ping("b"), ping("a", "working")]), { a: 2, b: 1 });
  assert.deepEqual(pingsByChannel([]), {});
  assert.equal(defaultChannelId([channel("chung"), channel("bugs")]), "chung");
  assert.equal(defaultChannelId([]), "");
});

test("channel_updated thay đúng kênh, giữ thứ tự", () => {
  const snap = { channels: [channel("chung"), channel("bugs")] };
  const next = applyRoomEvent(snap, { type: "channel_updated", channel: channel("chung", { description: "mới" }) });
  assert.deepEqual(ids(next.channels), ["chung", "bugs"]);
  assert.equal(next.channels[0].description, "mới");
  assert.equal(applyRoomEvent(next, { type: "channel_created", channel: channel("bugs") }).channels.length, 2);
});
