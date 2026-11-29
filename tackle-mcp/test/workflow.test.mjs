import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { test } from "node:test";
import { Client } from "@modelcontextprotocol/client";
import { StdioClientTransport } from "@modelcontextprotocol/client/stdio";
import { MongoClient, ObjectId } from "mongodb";

const serverPath = fileURLToPath(new URL("../dist/index.js", import.meta.url));
const testUri = process.env.TACKLE_TEST_MONGODB_URI;

async function connect(t, uri, scope) {
  const client = new Client({ name: "tackle-workflow-test", version: "1.0.0" });
  const transport = new StdioClientTransport({
    command: process.execPath,
    args: [serverPath],
    env: {
      TACKLE_MONGODB_URI: uri,
      ...(typeof scope === "string" ? { TACKLE_WORKSPACE_ID: scope } : scope),
    },
  });
  t.after(() => client.close());
  await client.connect(transport);
  return client;
}

test("stdio exposes the PM and AI backlog tools", { timeout: 10_000 }, async (t) => {
  const client = await connect(t, "mongodb://127.0.0.1:1", new ObjectId().toHexString());
  const { tools } = await client.listTools();
  assert.deepEqual(tools.map(({ name }) => name).sort(), [
    "claim_ai_issue", "create_issue", "get_ai_issue_image", "get_issue", "list_ai_backlog",
    "record_ai_issue_blocker", "search_issues", "search_projects", "submit_ai_issue_for_review", "update_issue",
  ]);
  const invalid = await client.callTool({
    name: "claim_ai_issue",
    arguments: { projectKey: "WEB", issueId: "not-an-id" },
  });
  assert.equal(invalid.isError, true);
  assert.match(invalid.content[0].text, /validation|invalid/i);
  for (const args of [{}, { projectKey: "WEB", projectName: "sm-tracker" }]) {
    const invalidSelector = await client.callTool({ name: "list_ai_backlog", arguments: args });
    assert.equal(invalidSelector.isError, true);
    assert.match(invalidSelector.content[0].text, /exactly one of projectKey or projectName/);
  }
});

test("AI tickets move through the review workflow on a MongoDB replica set", {
  skip: !testUri && "Set TACKLE_TEST_MONGODB_URI to a disposable replica set.",
  timeout: 30_000,
}, async (t) => {
  const mongo = new MongoClient(testUri, { useBigInt64: true, serverSelectionTimeoutMS: 5_000 });
  const workspaceId = new ObjectId().toHexString();
  const db = mongo.db(workspaceId);
  t.after(async () => {
    try {
      await db.dropDatabase();
    } finally {
      await mongo.close();
    }
  });

  const projectId = 9007199254740993n;
  const issues = db.collection("issues");
  const metadata = db.collection("workspace_metadata");
  const initialRevision = new ObjectId().toHexString();
  const issueOrder = ["31", "32", "33", "34", "35", "36"];
  await metadata.insertOne({
    _id: workspaceId, workspace_id: workspaceId, name: "Test workspace",
    format_version: 3n, revision: initialRevision, issue_order: issueOrder,
  });
  await db.collection("projects").insertMany([
    { _id: String(projectId), id: projectId, key: "WEB", name: "sm-tracker" },
    { _id: "2", id: 2n, key: "APP", name: "App" },
  ]);
  await issues.insertMany([
    ["31", projectId, 1n, "Backlog", "AI"],
    ["32", projectId, 2n, "Todo", "AI"],
    ["33", projectId, 3n, "Backlog", "AI "],
    ["34", projectId, 4n, "InProgress", "AI"],
    ["35", projectId, 5n, "Done", "AI"],
    ["36", 2n, 1n, "Backlog", "AI"],
  ].map(([_id, project_id, number, status, assignee]) => ({
    _id, project_id, number, status, assignee,
    title: "Fix the search form", description: "Preserve the user's query.",
    label: "Bug", priority: "High", picture_ids: _id === "31" ? ["31:2", "31:1"] : [],
  })));
  const png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC";
  await db.collection("pictures").insertMany([
    { _id: "31:1", issue_id: "32", png_base64: png },
    { _id: "31:2", issue_id: "31", png_base64: png },
  ]);

  const client = await connect(t, testUri, workspaceId);
  const other = await connect(t, testUri, workspaceId);
  const call = (name, args, connection = client) => connection.callTool({ name, arguments: args });
  const ticket = { projectKey: "WEB", issueId: "31" };
  const review = "submit_ai_issue_for_review";
  const claim = "claim_ai_issue";
  const list = "list_ai_backlog";
  const record = "record_ai_issue_blocker";
  const blocker = { ...ticket, blocker: "The integration check needs a test API key." };

  const firstPage = await call(list, { projectName: "SM-Tracker", limit: 1 });
  assert.deepEqual(firstPage.structuredContent.project, { key: "WEB", name: "sm-tracker" });
  assert.deepEqual(firstPage.structuredContent.issues.map((issue) => issue.reference), ["WEB-1"]);
  assert.equal(firstPage.structuredContent.nextAfterNumber, "1");
  const secondPage = await call(list, { projectKey: "web", afterNumber: "1" });
  assert.deepEqual(secondPage.structuredContent.issues.map(({ reference, status }) =>
    [reference, status]), [["WEB-2", "Backlog"]]);
  assert.equal(secondPage.structuredContent.nextAfterNumber, null);
  await db.collection("projects").updateOne({ key: "APP" }, { $set: { name: "SM-TRACKER" } });
  const ambiguous = await call(list, { projectName: "sm-tracker" });
  assert.equal(ambiguous.isError, true);
  assert.match(ambiguous.content[0].text, /Multiple projects match.*APP.*WEB/);
  assert.equal((await call(claim, { ...ticket, projectKey: "APP" })).isError, true);
  assert.equal((await call(claim, { ...ticket, issueId: "33" })).isError, true);
  assert.equal((await call(review, ticket)).isError, true);
  assert.equal((await call(review, { ...ticket, issueId: "35" })).isError, true);
  assert.equal((await call(record, blocker)).isError, true);
  assert.equal((await metadata.findOne({ _id: workspaceId })).revision, initialRevision);

  const claims = await Promise.all([call(claim, ticket), call(claim, ticket, other)]);
  const successes = claims.filter((result) => !result.isError);
  assert.equal(successes.length, 1);
  assert.equal(successes[0].structuredContent.issue.status, "InProgress");
  assert.equal(successes[0].structuredContent.issue.description, "Preserve the user's query.");
  assert.equal(successes[0].structuredContent.issue.attachmentCount, 2);
  const afterClaim = await metadata.findOne({ _id: workspaceId });
  assert.notEqual(afterClaim.revision, initialRevision);
  assert.equal(Number(afterClaim.format_version), 4);

  const image = "get_ai_issue_image";
  const imageArgs = { ...ticket, workspaceId, attachmentIndex: 1 };
  const attachment = await call(image, imageArgs);
  assert.deepEqual(attachment.content, [{ type: "image", data: png, mimeType: "image/png" }]);
  assert.equal((await call(image, { ...imageArgs, attachmentIndex: 2 })).isError, true);
  assert.equal((await call(image, { ...imageArgs, attachmentIndex: 3 })).isError, true);
  assert.equal((await call(image, { ...imageArgs, projectKey: "APP" })).isError, true);
  assert.equal((await metadata.findOne({ _id: workspaceId })).revision, afterClaim.revision);

  assert.equal((await call(record, { ...blocker, blocker: "  " })).isError, true);
  assert.equal((await call(record, { ...blocker, projectKey: "APP" })).isError, true);
  const recorded = await call(record, blocker);
  assert.equal(recorded.structuredContent.recorded, true);
  assert.equal(recorded.structuredContent.issue.status, "InProgress");
  const afterBlocker = await metadata.findOne({ _id: workspaceId });
  assert.notEqual(afterBlocker.revision, afterClaim.revision);
  assert.equal((await call(record, blocker)).structuredContent.recorded, false);
  assert.equal((await metadata.findOne({ _id: workspaceId })).revision, afterBlocker.revision);
  const blocked = await issues.findOne({ _id: ticket.issueId });
  assert.equal(blocked.status, "InProgress");
  assert.equal(blocked.description, `Preserve the user's query.\n\n## Codex blocker\n\n${blocker.blocker}`);

  const nextTicket = { ...ticket, issueId: "32" };
  assert.equal((await call(claim, nextTicket)).structuredContent.issue.status, "InProgress");
  assert.equal((await call(review, { ...nextTicket, status: "Done" })).isError, true);
  const beforeReview = await metadata.findOne({ _id: workspaceId });
  assert.equal((await call(review, nextTicket)).structuredContent.issue.status, "InReview");
  const afterReview = await metadata.findOne({ _id: workspaceId });
  assert.notEqual(afterReview.revision, beforeReview.revision);
  assert.deepEqual(afterReview.issue_order, issueOrder);
  assert.equal((await call(review, nextTicket)).structuredContent.moved, false);
  assert.equal((await call(record, { ...blocker, ...nextTicket })).isError, true);
  assert.equal((await metadata.findOne({ _id: workspaceId })).revision, afterReview.revision);
  const saved = await issues.findOne({ _id: nextTicket.issueId });
  assert.equal(saved.status, "InReview");
  assert.equal(saved.completed_at, undefined);
  assert.equal(saved.assignee, "AI");
  assert.equal(saved.description, "Preserve the user's query.");
  assert.deepEqual((await call(list, { projectKey: "WEB" })).structuredContent.issues, []);
});

test("account mode finds shared workspaces and scopes writes to the selected workspace", {
  skip: !testUri && "Set TACKLE_TEST_MONGODB_URI to a disposable replica set.",
  timeout: 30_000,
}, async (t) => {
  const mongo = new MongoClient(testUri, { serverSelectionTimeoutMS: 5_000 });
  const username = `mcp-test-${new ObjectId().toHexString()}`;
  const account = mongo.db("tackle_users");
  const memberships = account.collection("user_workspaces");
  const lifecycle = account.collection("workspace_lifecycle");
  const owned = new ObjectId().toHexString();
  const shared = new ObjectId().toHexString();
  const inaccessible = new ObjectId().toHexString();
  const deleted = new ObjectId().toHexString();
  t.after(async () => {
    try {
      await memberships.deleteOne({ username });
      await lifecycle.deleteOne({ _id: deleted });
      for (const id of [owned, shared, inaccessible, deleted]) {
        await mongo.db(id).dropDatabase();
      }
    } finally {
      await mongo.close();
    }
  });

  async function seed(id, name, owner, collaborators, projectName) {
    const db = mongo.db(id);
    await db.collection("workspace_metadata").insertOne({
      _id: id, workspace_id: id, name, username: owner, owner, collaborators, format_version: 5,
    });
    await db.collection("projects").insertOne({ _id: "2", id: 2, key: "WEB", name: projectName });
    await db.collection("issues").insertOne({
      _id: "3", project_id: 2, number: 1, title: name, description: "Issue description",
      status: "Backlog", assignee: "AI", priority: "High", label: "Bug",
    });
  }

  await memberships.insertOne({ username, workspace_ids: [owned, shared, deleted] });
  await seed(owned, "Personal", username, [], "Website");
  await seed(shared, "Shared", "other-owner", [username], "sm-tracker");
  await seed(inaccessible, "Private", "other-owner", [], "sm-tracker");
  await seed(deleted, "Deleted", username, [], "sm-tracker");
  await lifecycle.insertOne({ _id: deleted, deleted: true });

  const client = await connect(t, testUri, { TACKLE_USERNAME: username });
  const call = (name, args) => client.callTool({ name, arguments: args });
  const projects = await call("search_projects", { query: "WEB" });
  assert.deepEqual(projects.structuredContent.projects.map(({ workspace }) => workspace.id).sort(), [owned, shared].sort());
  const list = "list_ai_backlog";
  const claim = "claim_ai_issue";
  const firstPage = await call(list, { projectName: "sm-tracker" });
  assert.deepEqual(firstPage.structuredContent.workspace, { id: shared, name: "Shared" });
  const ticket = { projectKey: firstPage.structuredContent.project.key, issueId: "3" };
  assert.equal((await call(claim, ticket)).isError, true);
  for (const workspaceId of [inaccessible, deleted]) {
    assert.equal((await call(claim, { ...ticket, workspaceId })).isError, true);
  }

  const duplicate = await call(list, { projectKey: "WEB" });
  assert.equal(duplicate.isError, true);
  assert.match(duplicate.content[0].text, /Multiple projects match.*Personal.*Shared/);
  assert.deepEqual((await call(list, { projectKey: "WEB", workspace: "pERSONAL" }))
    .structuredContent.workspace, { id: owned, name: "Personal" });

  assert.equal((await call(claim, { ...ticket, workspaceId: shared })).structuredContent.issue.status,
    "InProgress");
  assert.equal((await mongo.db(owned).collection("issues").findOne({ _id: "3" })).status, "Backlog");
  const target = { projectKey: "WEB", workspaceId: shared };
  const fetched = (await call("get_issue", { ...target, number: "1" })).structuredContent;
  await mongo.db(shared).collection("workspace_metadata")
    .updateOne({ _id: shared }, { $set: { collaborators: [] } });
  const edit = await call("update_issue", {
    ...target, issueId: fetched.issue.issueId, revision: fetched.revision, changes: { status: "Done" },
  });
  assert.equal(edit.isError, true);
  const review = await call("submit_ai_issue_for_review", { ...ticket, workspaceId: shared });
  assert.equal(review.isError, true);
  assert.equal((await mongo.db(shared).collection("issues").findOne({ _id: "3" })).status, "InProgress");
});

test("PM tools search legacy records and atomically create and edit issues", {
  skip: !testUri && "Set TACKLE_TEST_MONGODB_URI to a disposable replica set.",
  timeout: 30_000,
}, async (t) => {
  const mongo = new MongoClient(testUri, { useBigInt64: true, serverSelectionTimeoutMS: 5_000 });
  const workspaceId = new ObjectId().toHexString();
  const db = mongo.db(workspaceId);
  t.after(async () => {
    try {
      await db.dropDatabase();
    } finally {
      await mongo.close();
    }
  });

  const projectId = 9007199254740993n;
  const legacyId = String(projectId + 1n);
  const metadata = db.collection("workspace_metadata");
  const projects = db.collection("projects");
  const issues = db.collection("issues");
  await metadata.insertOne({
    _id: workspaceId, workspace_id: workspaceId, name: "Personal", local_id: "1",
    username: "owner", collaborators: ["AI", "reviewer"], format_version: 2n,
    project_order: [String(projectId)], issue_order: [legacyId],
  });
  await projects.insertOne({
    _id: String(projectId), id: projectId, key: "WEB", name: "Website [EU]", next_issue: 3n,
    teamspace_id: 1n, description: "", color: 0,
  });
  await issues.insertOne({
    _id: legacyId, id: BigInt(legacyId), project_id: projectId, number: 1n, status: "Todo",
    title: "Fix [form]", description: "Original **Markdown**", assignee: "AI", label: "Bug",
    priority: "High", picture_ids: [`${legacyId}:1`],
  });

  await db.collection("pictures").insertOne({
    _id: `${legacyId}:1`, id: 1n, issue_id: legacyId,
    png_base64: "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGP4z8AAAAMBAQDJ/pLvAAAAAElFTkSuQmCC",
  });

  const client = await connect(t, testUri, workspaceId);
  const other = await connect(t, testUri, workspaceId);
  const call = (name, args, connection = client) => connection.callTool({ name, arguments: args });
  const target = { workspaceId, projectKey: "WEB" };
  const found = await call("search_projects", { query: "[eu]", workspace: "personal" });
  assert.deepEqual(found.structuredContent.projects.map(({ key, assignees }) => [key, assignees]),
    [["WEB", ["", "AI", "owner", "AI ", "reviewer"]]]);
  const legacy = await call("search_issues", {
    ...target, filters: { query: "[form]", status: "Backlog", assignee: "AI", starred: false, estimate: 0, cycle: "" },
  });
  assert.deepEqual(legacy.structuredContent.issues.map(({ reference, status }) => [reference, status]), [["WEB-1", "Backlog"]]);
  const fetch = (number) => call("get_issue", { ...target, number });
  const before = (await fetch("1")).structuredContent;
  assert.equal(before.issue.createdAt, null);
  assert.match(before.revision, /^issue-v1:/);

  const rejected = await call("create_issue", { ...target, fields: { title: "Invalid", assignee: "unknown" } });
  assert.equal(rejected.isError, true);
  assert.equal((await metadata.findOne({ _id: workspaceId })).next_id, undefined);
  const created = await Promise.all([
    call("create_issue", { ...target, fields: { title: "First", status: "Done", estimate: 4294967295, assignee: "AI " } }),
    call("create_issue", { ...target, fields: { title: "Second" } }, other),
  ]);
  assert.ok(created.every((result) => !result.isError), JSON.stringify(created));
  const saved = created.map((result) => result.structuredContent.issue);
  assert.deepEqual(saved.map(({ reference }) => reference).sort(), ["WEB-3", "WEB-4"]);
  assert.equal(saved[0].completedAt, saved[0].createdAt);
  assert.equal(saved[0].assignee, "AI ");
  assert.equal(saved[1].status, "Backlog");
  assert.equal(saved[1].priority, "Medium");
  assert.equal(saved[1].assignee, "AI");
  const afterCreate = await metadata.findOne({ _id: workspaceId });
  assert.equal(afterCreate.next_id, String(projectId + 4n));
  assert.deepEqual(afterCreate.issue_order, [legacyId, String(projectId + 2n), String(projectId + 3n)]);
  assert.equal(afterCreate.format_version, 5);
  assert.equal((await projects.findOne({ key: "WEB" })).next_issue, 5n);
  assert.equal((await issues.findOne({ _id: saved[0].issueId })).estimate, 4294967295n);
  const first = (await call("search_issues", { ...target, limit: 2 })).structuredContent;
  assert.equal(first.issues.length, 2);
  const next = (await call("search_issues", { ...target, afterNumber: first.nextAfterNumber })).structuredContent;
  assert.deepEqual(next.issues.map(({ reference }) => reference), ["WEB-4"]);

  const edit = (revision, changes) => call("update_issue", { ...target, issueId: legacyId, revision, changes });
  // Unrelated issue creation no longer invalidates this issue read.
  assert.equal((await edit(before.revision, { priority: "Low" })).isError, undefined);
  const sameRead = (await fetch("1")).structuredContent;
  const independent = await Promise.all([
    edit(sameRead.revision, { description: "Local desktop field" }),
    call("update_issue", { ...target, issueId: legacyId, revision: sameRead.revision, changes: { label: "Agent field" } }, other),
  ]);
  assert.ok(independent.every((result) => !result.isError), JSON.stringify(independent));
  const merged = (await fetch("1")).structuredContent;
  assert.equal(merged.issue.description, "Local desktop field");
  assert.equal(merged.issue.label, "Agent field");
  const conflicting = await Promise.all([
    edit(merged.revision, { title: "First writer" }),
    call("update_issue", { ...target, issueId: legacyId, revision: merged.revision, changes: { title: "Second writer" } }, other),
  ]);
  assert.equal(conflicting.filter((result) => result.isError).length, 1);
  assert.match(conflicting.find((result) => result.isError).content[0].text, /409 Conflict.*title/);
  const current = (await fetch("1")).structuredContent;
  assert.equal((await edit(current.revision, { status: "Backlog" })).structuredContent.updated, false);
  const moved = (await edit(current.revision, {
    status: "Done", priority: "Low", subtasks: [{ text: "Verify", done: true }],
  })).structuredContent.issue;
  assert.ok(moved.completedAt > 0);
  assert.equal(moved.createdAt, null);
  assert.equal(moved.description, "Local desktop field");
  assert.equal(moved.attachmentCount, 1);
  const done = (await fetch("1")).structuredContent;
  const edited = (await edit(done.revision, { label: "" })).structuredContent.issue;
  assert.equal(edited.completedAt, moved.completedAt);
  const reopen = (await fetch("1")).structuredContent;
  assert.equal((await edit(reopen.revision, { status: "InProgress" })).structuredContent.issue.completedAt, null);
  assert.deepEqual((await metadata.findOne({ _id: workspaceId })).issue_order, afterCreate.issue_order);
  const stored = await issues.findOne({ _id: legacyId });
  assert.equal(stored.completed_at, undefined);
  assert.equal(stored.number, 1n);
  assert.deepEqual(stored.picture_ids, [`${legacyId}:1`]);
  const unassigned = await call("create_issue", { ...target, fields: { title: "Explicitly unassigned", assignee: "" } });
  assert.ok(!unassigned.isError, JSON.stringify(unassigned));
  assert.equal(unassigned.structuredContent.issue.assignee, "");
  assert.equal((await issues.findOne({ _id: unassigned.structuredContent.issue.issueId })).assignee, "");
});

test("version 6 workspaces keep their cycle records through MCP writes", {
  skip: !testUri && "Set TACKLE_TEST_MONGODB_URI to a disposable replica set.",
  timeout: 30_000,
}, async (t) => {
  const mongo = new MongoClient(testUri, { useBigInt64: true, serverSelectionTimeoutMS: 5_000 });
  const workspaceId = new ObjectId().toHexString();
  const db = mongo.db(workspaceId);
  t.after(async () => {
    try {
      await db.dropDatabase();
    } finally {
      await mongo.close();
    }
  });
  const metadata = db.collection("workspace_metadata");
  // The highest record ID belongs to a cycle, so a missing counter must skip past it.
  const cycles = [
    { id: 9n, name: "Cycle 14", start: "2026-11-23", end: "2026-12-06" },
    { id: 10n, name: "Cycle 15", start: "2026-12-07", end: "2026-12-20" },
  ];
  await metadata.insertOne({
    _id: workspaceId, workspace_id: workspaceId, name: "Planned", local_id: "1",
    username: "owner", collaborators: [], format_version: 6n,
    project_order: ["2"], issue_order: ["3"], cycles,
  });
  await db.collection("projects").insertOne({
    _id: "2", id: 2n, key: "WEB", name: "Website", next_issue: 2n, teamspace_id: 1n, description: "", color: 0,
  });
  await db.collection("issues").insertOne({
    _id: "3", id: 3n, project_id: 2n, number: 1n, status: "Backlog", title: "Plan", description: "",
    assignee: "", label: "", priority: "Medium", cycle: "Retired cycle", picture_ids: [],
  });
  const client = await connect(t, testUri, workspaceId);
  const call = (name, args) => client.callTool({ name, arguments: args });
  const target = { workspaceId, projectKey: "WEB" };
  const read = (await call("get_issue", { ...target, number: "1" })).structuredContent;
  assert.equal(read.issue.cycle, "Retired cycle");
  const updated = await call("update_issue", {
    ...target, issueId: "3", revision: read.revision, changes: { cycle: "Cycle 15", starred: true },
  });
  assert.equal(updated.isError, undefined, JSON.stringify(updated));
  const created = await call("create_issue", { ...target, fields: { title: "Next", cycle: "Cycle 14" } });
  assert.equal(created.isError, undefined, JSON.stringify(created));
  assert.equal(created.structuredContent.issue.issueId, "11");
  const saved = await metadata.findOne({ _id: workspaceId });
  assert.deepEqual(saved.cycles, cycles);
  assert.equal(saved.format_version, 6n);
  assert.equal(saved.next_id, "12");
});
