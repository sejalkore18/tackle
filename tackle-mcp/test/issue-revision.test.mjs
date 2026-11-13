import assert from "node:assert/strict";
import { test } from "node:test";
import { issueRevision, mergeIssueChanges } from "../dist/issue-revision.js";

const original = { title: "Title", description: "Markdown", status: "Backlog", priority: "Medium",
  assignee: "AI", label: "", estimate: 0, cycle: "", starred: false, subtasks: [] };
const token = issueRevision("workspace", "1", "old", original);
const merge = (current, changes, revision = token, id = "1") =>
  mergeIssueChanges("workspace", id, revision, "new", current, changes);

test("a stale MCP read merges independent fields and ignores unchanged fields", () => {
  const current = { ...original, description: "Agent changed this" };
  assert.deepEqual(merge(current, { title: "Local title", description: original.description }), { title: "Local title" });
  assert.deepEqual(merge(current, { description: current.description }), { description: current.description });
});

test("same-field MCP edits fail with 409 and no partial patch", () => {
  const current = { ...original, description: "Agent changed this" };
  assert.throws(() => merge(current, { title: "Independent", description: "My change" }), /409 Conflict: Concurrent edits to description/);
  assert.deepEqual(current, { ...original, description: "Agent changed this" });
});

test("tokens work across instances, are scoped, bounded, and retain legacy revision checks", () => {
  assert.ok(token.length < 4096);
  assert.ok(!token.includes(original.description));
  assert.throws(() => merge(original, { title: "Changed" }, token, "2"), /409 Conflict/);
  for (const invalid of ["issue-v1:invalid", "issue-v1:" + "A".repeat(4096), "old", null]) {
    assert.throws(() => merge(original, { title: "Changed" }, invalid), /409 Conflict/);
  }
  assert.deepEqual(mergeIssueChanges("workspace", "1", "old", "old", original, { title: "Changed" }), { title: "Changed" });
});
