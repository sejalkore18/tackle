import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { blankIssue, cycleState, issueInput } from "../src/lib/model";
import { applyMutation, equalRecords } from "../src/server/mutations";
import { restore } from "../src/server/records";
import { id, nativeRecords } from "./fixtures";
test("new issues default to AI while explicit assignments and existing issues are preserved", () => {
  for (const assignee of ["AI", "", "test-user", "AI "]) {
    const records = nativeRecords();
    const draft = blankIssue("2");
    assert.equal(draft.assignee, "AI");
    const changed = applyMutation(
      id,
      records,
      {
        type: "saveIssue",
        issue: { ...draft, title: "Default assignment", assignee },
      },
      100,
    );
    assert.equal(restore(id, changed).issues.at(-1)?.assignee, assignee);
    assert.deepEqual(
      changed.issues.slice(0, records.issues.length),
      records.issues,
    );
  }
});
test("supported native formats retain IDs, ordering, and unknown dates without rewriting", () => {
  for (let v = 1; v <= 6; v++) {
    const saved = nativeRecords(v),
      copy = structuredClone(saved),
      view = restore(id, saved);
    assert.equal(view.projects[0].id, "2");
    assert.equal(view.issues[0].number, "1");
    assert.equal(view.issues[9].completedAt, null);
    if (v < 3) assert.equal(view.issues[0].createdAt, null);
    assert.deepEqual(saved, copy);
  }
});
test("IDs above JavaScript's safe range remain exact across edits", () => {
  const r = nativeRecords();
  r.metadata.next_id = "9007199254740993";
  const changed = applyMutation(
    id,
    r,
    {
      type: "saveIssue",
      issue: { ...blankIssue("2"), title: "Exact identity" },
    },
    100,
  );
  const issue = restore(id, changed).issues.at(-1)!;
  assert.equal(issue.id, "9007199254740993");
  assert.equal(changed.metadata.next_id, "9007199254740994");
  assert.equal(issue.number, "11");
  assert.equal(r.metadata.next_id, "9007199254740993");
});
test("a cancelled/no-op move retains order, legacy status, dates and version", () => {
  const r = nativeRecords(1);
  r.issues[0].status = "Todo";
  const same = applyMutation(
    id,
    r,
    { type: "moveIssue", id: "5", status: "Backlog", before: "6" },
    100,
  );
  assert.ok(equalRecords(r, same));
  const end = applyMutation(
    id,
    r,
    { type: "moveIssue", id: "9", status: "Backlog", before: null },
    100,
  );
  assert.ok(equalRecords(r, end));
  const cancelled = applyMutation(
    id,
    r,
    { type: "moveIssue", id: "5", status: "Done", before: "5" },
    100,
  );
  assert.ok(equalRecords(r, cancelled));
});
test("status transitions set completion only once and clear it when reopened", () => {
  const r = nativeRecords();
  const done = applyMutation(
    id,
    r,
    { type: "moveIssue", id: "5", status: "Done", before: null },
    100,
  );
  assert.equal(
    restore(id, done).issues.find((i) => i.id === "5")?.completedAt,
    100,
  );
  const again = applyMutation(
    id,
    done,
    { type: "moveIssue", id: "5", status: "Done", before: null },
    200,
  );
  assert.equal(
    restore(id, again).issues.find((i) => i.id === "5")?.completedAt,
    100,
  );
  const open = applyMutation(
    id,
    again,
    { type: "moveIssue", id: "5", status: "InReview", before: null },
    300,
  );
  assert.equal(
    restore(id, open).issues.find((i) => i.id === "5")?.completedAt,
    null,
  );
});
test("editing a native issue preserves source Markdown, unknown fields and its original identity", () => {
  const r = nativeRecords(),
    view = restore(id, r),
    i = view.issues[0];
  r.issues[0].future_extension = { preserve: true };
  const input = issueInput.parse({
    id: i.id,
    projectId: i.projectId,
    title: "Updated",
    description: "# Source\n\n**unchanged**\n",
    status: i.status,
    priority: i.priority,
    assignee: i.assignee,
    label: i.label,
    estimate: i.estimate,
    cycle: i.cycle,
    starred: i.starred,
    subtasks: i.subtasks,
  });
  const changed = applyMutation(
    id,
    r,
    { type: "saveIssue", issue: input },
    100,
  );
  assert.equal(changed.issues[0].number, 1n);
  assert.equal(changed.issues[0].description, input.description);
  assert.deepEqual(changed.issues[0].future_extension, { preserve: true });
  assert.deepEqual(changed.metadata.issue_order, r.metadata.issue_order);
});
test("malformed records and unsupported versions fail closed", () => {
  for (const mutate of [
    (r: ReturnType<typeof nativeRecords>) => {
      r.metadata.format_version = 7;
    },
    (r: ReturnType<typeof nativeRecords>) => {
      r.metadata.issue_order.push("5");
    },
    (r: ReturnType<typeof nativeRecords>) => {
      r.issues[0].title = "";
    },
    (r: ReturnType<typeof nativeRecords>) => {
      r.metadata.next_id = "1";
    },
  ]) {
    const r = nativeRecords();
    mutate(r);
    assert.throws(() => restore(id, r), /preserved/);
  }
});

test("native picture bytes survive issue edits and corrupt PNG data blocks writes", () => {
  const r = nativeRecords();
  const png = readFileSync(
    new URL("../../assets/Tackle-mark.png", import.meta.url),
  );
  r.issues[0].picture_ids = ["5:native-picture"];
  r.pictures.push({
    _id: "5:native-picture",
    issue_id: "5",
    id: "native-picture",
    width: png.readUInt32BE(16),
    height: png.readUInt32BE(20),
    png_base64: png.toString("base64"),
  });
  const view = restore(id, r);
  assert.equal(view.issues[0].pictures[0].id, "native-picture");
  const changed = applyMutation(
    id,
    r,
    { type: "moveIssue", id: "5", status: "InProgress", before: null },
    100,
  );
  assert.deepEqual(changed.pictures, r.pictures);
  assert.deepEqual(changed.issues[0].picture_ids, ["5:native-picture"]);
  const corrupted = Buffer.from(png);
  corrupted[corrupted.length - 1] ^= 1;
  r.pictures[0].png_base64 = corrupted.toString("base64");
  assert.throws(() => restore(id, r), /preserved/);
});

const nativeCycles = () => [
  { id: 20n, name: "Cycle 14", start: "2026-11-23", end: "2026-12-06" },
  { id: 21n, name: "Cycle 15", start: "2026-12-07", end: "2026-12-20" },
];
test("version 6 cycle records load and survive every mutation unchanged", () => {
  const r = nativeRecords(6);
  r.metadata.cycles = nativeCycles();
  r.metadata.next_id = "22";
  const view = restore(id, r);
  assert.deepEqual(view.cycles, [
    { id: "20", name: "Cycle 14", start: "2026-11-23", end: "2026-12-06" },
    { id: "21", name: "Cycle 15", start: "2026-12-07", end: "2026-12-20" },
  ]);
  // Free-text issue cycles stay as saved, even without a matching record.
  assert.equal(view.issues[0].cycle, "Cycle 14 · Active");
  const changed = applyMutation(
    id,
    r,
    {
      type: "saveIssue",
      issue: { ...blankIssue("2"), title: "Planned", cycle: "Cycle 15" },
    },
    100,
  );
  assert.deepEqual(changed.metadata.cycles, nativeCycles());
  assert.equal(changed.metadata.format_version, 6);
  assert.equal(restore(id, changed).issues.at(-1)?.id, "22");
  const renamed = applyMutation(
    id,
    r,
    { type: "renameWorkspace", name: "Renamed" },
    100,
  );
  assert.deepEqual(renamed.metadata.cycles, nativeCycles());
});
test("malformed cycle records keep the workspace read-only", () => {
  const cases: ((c: ReturnType<typeof nativeCycles>) => void)[] = [
    (c) => (c[1].name = "cycle 14"),
    (c) => (c[1].name = " "),
    (c) => (c[1].name = " Cycle 15"),
    (c) => (c[1].end = "2026-12-01"),
    (c) => (c[1].start = "2026-02-30"),
    (c) => (c[1].start = "2026-1-05"),
    (c) => (c[1].id = 5n),
  ];
  for (const mutate of cases) {
    const r = nativeRecords(6),
      list = nativeCycles();
    mutate(list);
    r.metadata.cycles = list;
    r.metadata.next_id = "22";
    assert.throws(() => restore(id, r), /preserved/);
  }
  const legacy = nativeRecords(5);
  legacy.metadata.cycles = nativeCycles();
  legacy.metadata.next_id = "22";
  assert.throws(() => restore(id, legacy), /preserved/);
});
test("cycle state follows the local calendar date with inclusive ends", () => {
  const cycle = { id: "1", name: "A", start: "2026-11-02", end: "2026-11-15" };
  assert.equal(cycleState(cycle, new Date(2026, 10, 1, 23, 59)), "Upcoming");
  assert.equal(cycleState(cycle, new Date(2026, 10, 2, 0, 0)), "Active");
  assert.equal(cycleState(cycle, new Date(2026, 10, 15, 23, 59)), "Active");
  assert.equal(cycleState(cycle, new Date(2026, 10, 16)), "Completed");
});
test("deleting a project removes only its issues and pictures and checks the typed name", () => {
  const r = nativeRecords();
  const png = readFileSync(
    new URL("../../assets/Tackle-mark.png", import.meta.url),
  );
  r.issues[0].picture_ids = ["5:native-picture"];
  r.pictures.push({
    _id: "5:native-picture",
    issue_id: "5",
    id: "native-picture",
    width: png.readUInt32BE(16),
    height: png.readUInt32BE(20),
    png_base64: png.toString("base64"),
  });
  r.projects[1].next_issue = 4n;
  r.issues.push({
    ...r.issues[1],
    _id: "15",
    id: 15n,
    project_id: 3n,
    number: 3n,
  });
  r.metadata.issue_order = [...r.metadata.issue_order, "15"];
  const before = structuredClone(r);
  assert.throws(
    () =>
      applyMutation(
        id,
        r,
        { type: "deleteProject", id: "2", confirmation: "platform" },
        100,
      ),
    /exactly/,
  );
  assert.deepEqual(r, before);
  const changed = applyMutation(
    id,
    r,
    { type: "deleteProject", id: "2", confirmation: " Platform " },
    100,
  );
  assert.deepEqual(r, before);
  const view = restore(id, changed);
  assert.deepEqual(
    view.projects.map((p) => p.id),
    ["3", "4"],
  );
  assert.deepEqual(
    view.issues.map((i) => [i.id, i.number]),
    [["15", "3"]],
  );
  assert.equal(view.projects[0].nextIssue, "4");
  assert.deepEqual(changed.pictures, []);
  assert.equal(changed.metadata.next_id, r.metadata.next_id);
});
