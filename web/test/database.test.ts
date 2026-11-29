import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import { MongoMemoryReplSet } from "mongodb-memory-server";
import { NextRequest } from "next/server";
import { blankIssue } from "../src/lib/model";
import {
  backupWorkspace,
  commitWorkspace,
  createWorkspace,
  database,
  listWorkspaces,
  loadPicture,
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
  assert.deepEqual(await listWorkspaces("revoked"), []);
});
test("only members can download a backup built from confirmed server state", async () => {
  const { name, json } = await backupWorkspace("test-user", id);
  const saved = JSON.parse(json);
  assert.equal(name, "Studio");
  assert.equal(saved.teamspaces[0].name, "Studio");
  assert.equal(saved.projects.length, 3);
  assert.equal(saved.issues.length, 10);
  await assert.rejects(backupWorkspace("outsider", id), /access/);
  await assert.rejects(backupWorkspace("revoked", id), /access/);
});
test("background revalidation checks access and detects native membership updates without a new revision", async () => {
  const client = await database();
  const metadata = client.db(id).collection<MongoRecord>("workspace_metadata");
  const owner = await loadWorkspace("test-user", id);
  assert.ok(owner.loadVersion);
  const current = { current: owner.loadVersion };
  assert.equal(await loadWorkspace("test-user", id, current), undefined);
  await assert.rejects(loadWorkspace("revoked", id, current), /access/);
  try {
    await metadata.updateOne(
      { _id: id },
      { $set: { collaborators: ["revoked"] } },
    );
    const updated = await loadWorkspace("test-user", id, current);
    assert.equal(updated?.revision, owner.revision);
    assert.notEqual(updated?.loadVersion, owner.loadVersion);
    assert.deepEqual(updated?.members, ["test-user", "revoked"]);
    assert.deepEqual(await listWorkspaces("revoked"), [
      { id, name: owner.name },
    ]);
  } finally {
    await metadata.updateOne({ _id: id }, { $set: { collaborators: [] } });
  }
});
test("opening a workspace defers picture bytes while image reads and writes validate them", async () => {
  const db = (await database()).db(id);
  const issues = db.collection<MongoRecord>("issues");
  const pictures = db.collection<MongoRecord>("pictures");
  const png = readFileSync(
    new URL("../../assets/Tackle-mark.png", import.meta.url),
  );
  const picture = {
    id: "native-picture",
    width: png.readUInt32BE(16),
    height: png.readUInt32BE(20),
  };
  const key = "5:native-picture";
  try {
    await issues.updateOne({ _id: "5" }, { $set: { picture_ids: [key] } });
    await pictures.insertOne({
      _id: key,
      ...picture,
      issue_id: "5",
      png_base64: png.toString("base64"),
    });
    const snapshot = await loadWorkspace("test-user", id);
    assert.deepEqual(snapshot.issues[0].pictures, [picture]);
    assert.deepEqual(await loadPicture("test-user", id, "5", picture.id), png);
    await assert.rejects(
      loadPicture("test-user", id, "6", picture.id),
      /not found/,
    );

    const damaged = Buffer.from(png);
    damaged[damaged.length - 1] ^= 1;
    const png_base64 = damaged.toString("base64");
    await pictures.updateOne({ _id: key }, { $set: { png_base64 } });
    assert.deepEqual(
      (await loadWorkspace("test-user", id)).issues[0].pictures,
      [picture],
    );
    await assert.rejects(
      loadPicture("test-user", id, "5", picture.id),
      /preserved/,
    );
    await assert.rejects(
      loadWorkspace("test-user", id, {
        current: snapshot.loadVersion,
        verifyPictures: true,
      }),
      /preserved/,
    );
    await assert.rejects(
      commitWorkspace(
        "test-user",
        id,
        snapshot.revision,
        { type: "renameWorkspace", name: "Skipped" },
        randomUUID(),
      ),
      /preserved/,
    );
    assert.equal(
      (await pictures.findOne({ _id: key }))?.png_base64,
      png_base64,
    );
    assert.equal(
      (await loadWorkspace("test-user", id)).revision,
      snapshot.revision,
    );
  } finally {
    await issues.updateOne({ _id: "5" }, { $set: { picture_ids: [] } });
    await pictures.deleteOne({ _id: key });
  }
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
  assert.equal(saved.issues.at(-1)?.id, original.nextRecordId);
  const advanced = await commitWorkspace(
    "test-user",
    id,
    saved.revision,
    {
      type: "saveIssue",
      issue: {
        ...operation.issue,
        id: original.nextRecordId,
        title: "Edited after creation",
      },
    },
    randomUUID(),
  );
  const retried = await commitWorkspace(
    "test-user",
    id,
    original.revision,
    operation,
    requestId,
  );
  assert.equal(retried.issues.length, saved.issues.length);
  assert.equal(retried.revision, advanced.revision);
  assert.equal(retried.committedRevision, saved.revision);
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
  assert.deepEqual(await listWorkspaces("test-user"), []);
  await assert.rejects(
    loadWorkspace("test-user", id, { current: original.loadVersion }),
    /access/,
  );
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
test("project deletion is atomic and leaves other projects and numbers intact", async () => {
  const created = await createWorkspace("test-user", "Deletion");
  let w = created;
  const save = async (operation: Parameters<typeof commitWorkspace>[3]) =>
    (w = await commitWorkspace(
      "test-user",
      created.id,
      w.revision,
      operation,
      randomUUID(),
    ));
  for (const [name, key] of [
    ["Keep", "KEEP"],
    ["Remove", "RM"],
  ])
    await save({
      type: "saveProject",
      project: { name, key, color: 0, description: "" },
    });
  const [keep, remove] = w.projects;
  for (const project of [keep, remove, keep])
    await save({
      type: "saveIssue",
      issue: { ...blankIssue(project.id), title: `In ${project.key}` },
    });
  const before = await loadWorkspace("test-user", created.id);
  await assert.rejects(
    save({ type: "deleteProject", id: remove.id, confirmation: "remove" }),
    /exactly/,
  );
  assert.deepEqual(await loadWorkspace("test-user", created.id), before);
  await save({ type: "deleteProject", id: remove.id, confirmation: "Remove" });
  const after = await loadWorkspace("test-user", created.id);
  assert.deepEqual(
    after.projects.map((p) => p.name),
    ["Keep"],
  );
  assert.deepEqual(
    after.issues.map((i) => [i.title, i.number]),
    [
      ["In KEEP", "1"],
      ["In KEEP", "2"],
    ],
  );
  assert.equal(after.projects[0].nextIssue, "3");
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
