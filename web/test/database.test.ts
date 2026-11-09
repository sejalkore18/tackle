import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { randomUUID } from "node:crypto";
import { MongoMemoryReplSet } from "mongodb-memory-server";
import { NextRequest } from "next/server";
import { blankIssue } from "../src/lib/model";
import {
  commitWorkspace,
  createWorkspace,
  database,
  loadWorkspace,
  type MongoRecord,
} from "../src/server/database";
import {
  authenticate,
  cookieName,
  sessionUser,
  logout,
} from "../src/server/auth";
import { checkOrigin } from "../src/server/http";
import { id, nativeRecords } from "./fixtures";
process.env.MONGOMS_DOWNLOAD_DIR = "/tmp/tackle-mongodb-binaries";
let replica: MongoMemoryReplSet;
before(
  async () => {
    replica = await MongoMemoryReplSet.create({ replSet: { count: 1 } });
    // Always override inherited configuration. These tests cannot use real data.
    process.env.TACKLE_MONGODB_URI = replica.getUri();
    const client = await database(),
      records = nativeRecords();
    for (const [collection, documents] of Object.entries({
      workspace_metadata: [records.metadata],
      projects: records.projects,
      issues: records.issues,
    }))
      await client.db(id).collection(collection).insertMany(documents);
    await client.db(id).createCollection("pictures");
    await client.db(id).createCollection("web_mutations");
    await client.db("tackle_users").createCollection("workspace_lifecycle");
    await client
      .db("tackle_users")
      .collection("user_workspaces")
      .insertOne({ username: "test-user", workspace_ids: [id] });
  },
  { timeout: 180_000 },
);
after(async () => {
  if (replica) {
    await (await database()).close();
    await replica.stop();
  }
});
const req = (token?: string) =>
  new NextRequest("http://localhost:3100/api/auth", {
    headers: {
      origin: "http://localhost:3100",
      ...(token ? { cookie: `${cookieName}=${token}` } : {}),
    },
  });
test("native-compatible Argon2 accounts use revocable, expiring server sessions", async () => {
  const signed = await authenticate(
    req(),
    "test-user",
    "test-password-only",
    true,
  );
  assert.equal(await sessionUser(req(signed.token)), "test-user");
  await assert.rejects(
    authenticate(req(), "test-user", "wrong", false),
    /Incorrect/,
  );
  const second = await authenticate(
    req(),
    "test-user",
    "test-password-only",
    false,
  );
  assert.notEqual(second.token, signed.token);
  await logout(req(signed.token));
  await assert.rejects(sessionUser(req(signed.token)), /expired/);
  const stored = await (
    await database()
  )
    .db("tackle_users")
    .collection("user_auth")
    .findOne({ username: "test-user" });
  assert.ok(
    stored?.password_hash.startsWith("$argon2id$v=19$m=19456,t=2,p=1$"),
  );
  assert.equal(stored?.password, undefined);
});
test("authorization checks both membership and owner/collaborator metadata", async () => {
  await assert.rejects(loadWorkspace("outsider", id), /access/);
  const client = await database();
  await client
    .db("tackle_users")
    .collection("user_workspaces")
    .insertOne({ username: "revoked", workspace_ids: [id] });
  await assert.rejects(loadWorkspace("revoked", id), /access/);
});
test("transactional saves are revision-safe and retrying a lost response never duplicates an issue", async () => {
  const original = await loadWorkspace("test-user", id),
    operation = {
      type: "saveIssue" as const,
      issue: { ...blankIssue("2"), title: "Created on web" },
    },
    requestId = randomUUID();
  const saved = await commitWorkspace(
    "test-user",
    id,
    original.revision,
    operation,
    requestId,
  );
  assert.equal(saved.issues.length, original.issues.length + 1);
  const retried = await commitWorkspace(
    "test-user",
    id,
    original.revision,
    operation,
    requestId,
  );
  assert.equal(retried.issues.length, saved.issues.length);
  await assert.rejects(
    commitWorkspace(
      "test-user",
      id,
      original.revision,
      { type: "renameWorkspace", name: "Stale overwrite" },
      randomUUID(),
    ),
    /another device/,
  );
  assert.equal((await loadWorkspace("test-user", id)).name, original.name);
});
test("a database write failure rolls back all record and metadata changes", async () => {
  const client = await database(),
    original = await loadWorkspace("test-user", id);
  await client.db(id).command({
    collMod: "issues",
    validator: { title: { $ne: "Reject this write" } },
    validationLevel: "strict",
  });
  await assert.rejects(
    commitWorkspace(
      "test-user",
      id,
      original.revision,
      {
        type: "saveIssue",
        issue: { ...blankIssue("2"), title: "Reject this write" },
      },
      randomUUID(),
    ),
  );
  assert.deepEqual(await loadWorkspace("test-user", id), original);
  await client.db(id).command({ collMod: "issues", validator: {} });
});
test("unsupported persisted data remains intact and blocks mutations", async () => {
  const client = await database(),
    collection = client.db(id).collection<MongoRecord>("workspace_metadata");
  const original = await loadWorkspace("test-user", id);
  await collection.updateOne({ _id: id }, { $set: { format_version: 99 } });
  await assert.rejects(
    commitWorkspace(
      "test-user",
      id,
      original.revision,
      { type: "renameWorkspace", name: "Reset" },
      randomUUID(),
    ),
    /preserved/,
  );
  assert.equal((await collection.findOne({ _id: id }))?.format_version, 99);
  await collection.updateOne({ _id: id }, { $set: { format_version: 5 } });
});
test("permanent deletion receipts prevent stale web clients from recreating native workspaces", async () => {
  const client = await database(),
    original = await loadWorkspace("test-user", id);
  await client
    .db("tackle_users")
    .collection<MongoRecord>("workspace_lifecycle")
    .updateOne({ _id: id }, { $set: { deleted: true } }, { upsert: true });
  await assert.rejects(
    commitWorkspace(
      "test-user",
      id,
      original.revision,
      { type: "renameWorkspace", name: "Recreated" },
      randomUUID(),
    ),
    /access/,
  );
  assert.equal(
    (
      await client
        .db(id)
        .collection<MongoRecord>("workspace_metadata")
        .findOne({ _id: id })
    )?.name,
    original.name,
  );
});
test("new cloud workspaces use the same native metadata, counters and membership format", async () => {
  const requestId = randomUUID();
  const created = await createWorkspace(
    "test-user",
    "New workspace",
    requestId,
  );
  assert.equal(
    (await createWorkspace("test-user", "New workspace", requestId)).id,
    created.id,
  );
  assert.equal(created.owner, "test-user");
  assert.deepEqual(created.projects, []);
  const saved = await commitWorkspace(
    "test-user",
    created.id,
    created.revision,
    {
      type: "saveProject",
      project: { name: "Website", key: "WEB", color: 0, description: "" },
    },
    randomUUID(),
  );
  assert.equal(saved.projects[0].id, "2");
});
test("cross-origin writes and missing origin headers fail closed", () => {
  process.env.TACKLE_APP_ORIGIN = "https://tackle.example";
  assert.throws(
    () =>
      checkOrigin(
        new NextRequest("https://tackle.example/api/workspaces", {
          headers: {
            origin: "https://attacker.example",
            "content-type": "application/json",
          },
        }),
      ),
    /originate/,
  );
  assert.throws(
    () => checkOrigin(new NextRequest("https://tackle.example/api/workspaces")),
    /originate/,
  );
  assert.doesNotThrow(() =>
    checkOrigin(
      new NextRequest("https://tackle.example/api/workspaces", {
        headers: {
          origin: "https://tackle.example",
          "content-type": "application/json",
        },
      }),
    ),
  );
});
