import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { build } from "esbuild";

const entry = fileURLToPath(new URL("../src/overview/crew/crewModel.ts", import.meta.url));
const out = await build({ entryPoints: [entry], bundle: true, format: "esm", write: false, platform: "node" });
const { layoutSeats, recentFlows, flowLabel, shortRole, tableFor } = await import(
  `data:text/javascript,${encodeURIComponent(out.outputFiles[0].text)}`
);

const member = (name, role, cli = "claude") => ({ id: name, name, role, cli, state: "standby" });
const msg = (seq, from_name, to_name, kind, round_no = 1) => ({ id: `m${seq}`, seq, from_name, to_name, kind, round_no });
const team = [member("Marcus", "dev-backend"), member("Devon", "qa", "codex")];

test("Arthur ở đỉnh, không bị nhân đôi khi đã là thành viên", () => {
  const seats = layoutSeats(team);
  assert.deepEqual(seats.map((s) => s.name), ["Arthur", "Marcus", "Devon"]);
  assert.equal(seats[0].cli, null);
  assert.deepEqual([seats[0].x, seats[0].y], [210, 56]);
  assert.ok(seats[1].x > 210 && seats[2].x < 210);
  const withLead = layoutSeats([member("Arthur", "lead", "agy"), ...team]);
  assert.equal(withLead.length, 3);
  assert.equal(withLead[0].cli, "agy");
});

test("chỉ vẽ tối đa 4 luồng điều phối mới nhất, bỏ thinking và tên lạ", () => {
  const seats = layoutSeats(team);
  const flows = recentFlows([
    msg(1, "Arthur", "Marcus", "assign"),
    msg(2, "Arthur", "Devon", "assign"),
    msg(3, "Marcus", "Devon", "handoff"),
    msg(4, "Devon", "Marcus", "bugfix"),
    msg(5, "Devon", "Arthur", "escalate"),
    msg(6, "Marcus", "Arthur", "thinking"),
    msg(7, "Ghost", "Marcus", "assign"),
    msg(8, "Devon", "Marcus", "bugfix", 2),
  ], seats, 18);
  assert.deepEqual(flows.map((f) => f.msg.seq), [2, 3, 5, 8]);
  assert.match(flows[0].d, /^M[\d. ]+ Q[\d. -]+ [\d. ]+$/);
});

test("nhãn role và luồng", () => {
  assert.equal(shortRole("dev-frontend"), "UI");
  assert.equal(shortRole("QA"), "QA");
  assert.equal(flowLabel(msg(1, "Devon", "Marcus", "bugfix")), "Devon → Marcus (1/2)");
  assert.match(flowLabel(msg(2, "Devon", "Arthur", "escalate")), /^↑ leo thang/);
});

test("trên 8 ghế thì nới rộng elip để thẻ tên không sát nhau", () => {
  const big = Array.from({ length: 9 }, (_, i) => member(`Dev${i + 1}`, "backend"));
  const seats = layoutSeats(big);
  assert.equal(seats.length, 10);
  assert.ok(tableFor(10).rx > tableFor(8).rx);
  assert.ok(seats[0].y < 56);
});
