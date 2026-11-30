import assert from "node:assert/strict";
import { after, before, test } from "node:test";
import { createHash, randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import { MongoMemoryReplSet } from "mongodb-memory-server";
import { NextRequest } from "next/server";
import { blankIssue } from "../src/lib/model";
import {
  backupWorkspace,
  commitWorkspace,
  copyProject,
  createWorkspace,
  database,
  deleteWorkspace,
  listWorkspaces,
  resumeWorkspaceDeletions,
  stagePictureChunk,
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
test("copying a project keeps its issues, order, and full pictures and leaves the source intact", async () => {
  const client = await database();
  const source = await createWorkspace("test-user", "Copy source"),
    target = await createWorkspace("test-user", "Copy target");
  let w = source;
  const save = async (
    workspace: string,
    revision: string | null,
    operation: Parameters<typeof commitWorkspace>[3],
  ) =>
    commitWorkspace("test-user", workspace, revision, operation, randomUUID());
  w = await save(source.id, w.revision, {
    type: "saveProject",
    project: { name: "Studio app", key: "APP", color: 3, description: "Ship" },
  });
  const project = w.projects[0];
  for (const [title, status] of [
    ["First", "Done"],
    ["Second", "Backlog"],
    ["Third", "InReview"],
  ] as const)
    w = await save(source.id, w.revision, {
      type: "saveIssue",
      issue: {
        ...blankIssue(project.id, status),
        title,
        starred: title === "Second",
        subtasks: [{ text: "Check", done: true }],
      },
    });
  // Reorder so the copy must follow saved order, not record IDs.
  w = await save(source.id, w.revision, {
    type: "moveIssue",
    id: w.issues[2].id,
    status: "InReview",
    before: null,
  });
  const png = readFileSync(
    new URL("../../assets/Tackle-mark.png", import.meta.url),
  );
  const second = w.issues.find((i) => i.title === "Second")!,
    key = `${second.id}:native-picture`;
  await client
    .db(source.id)
    .collection<MongoRecord>("issues")
    .updateOne({ _id: second.id }, { $set: { picture_ids: [key] } });
  await client
    .db(source.id)
    .collection<MongoRecord>("pictures")
    .insertOne({
      _id: key,
      id: "native-picture",
      issue_id: second.id,
      width: png.readUInt32BE(16),
      height: png.readUInt32BE(20),
      png_base64: png.toString("base64"),
    });
  let t = await save(target.id, target.revision, {
    type: "saveProject",
    project: { name: "Website", key: "WEB", color: 0, description: "" },
  });
  const before = await loadWorkspace("test-user", source.id),
    targetBefore = await loadWorkspace("test-user", target.id);
  const copy = (key: string, requestId = randomUUID(), user = "test-user") =>
    copyProject(user, source.id, project.id, target.id, key, requestId);
  await assert.rejects(copy("web"), /already used/);
  await assert.rejects(copy("TOO-LONG!"), /1–8 letters/);
  await assert.rejects(
    copyProject(
      "test-user",
      source.id,
      project.id,
      source.id,
      "NEW",
      randomUUID(),
    ),
    /different workspace/,
  );
  await assert.rejects(copy("NEW", randomUUID(), "outsider"), /access/);
  assert.deepEqual(await loadWorkspace("test-user", target.id), targetBefore);

  const requestId = randomUUID();
  const result = await copy(" app2 ", requestId);
  assert.deepEqual(await copy("OTHER", requestId), result);
  t = await loadWorkspace("test-user", target.id);
  assert.deepEqual(await loadWorkspace("test-user", source.id), before);
  const copied = t.projects.find((p) => p.id === result.project)!;
  assert.deepEqual(
    t.projects.map((p) => p.key),
    ["WEB", "APP2"],
  );
  assert.deepEqual(
    { ...copied, id: project.id, key: project.key },
    before.projects[0],
  );
  const strip = ({
    id: _,
    projectId: __,
    pictures,
    ...rest
  }: (typeof t.issues)[number]) => ({
    ...rest,
    pictures: pictures.map(({ width, height, id }) => ({ id, width, height })),
  });
  assert.deepEqual(
    t.issues.filter((i) => i.projectId === copied.id).map(strip),
    before.issues.map(strip),
  );
  const copiedSecond = t.issues.find(
    (i) => i.projectId === copied.id && i.title === "Second",
  )!;
  assert.notEqual(copiedSecond.id, second.id);
  assert.deepEqual(
    await loadPicture(
      "test-user",
      target.id,
      copiedSecond.id,
      "native-picture",
    ),
    png,
  );
  assert.deepEqual(
    await loadPicture("test-user", source.id, second.id, "native-picture"),
    png,
  );
});
test("saved pictures keep exact PNG bytes, alpha, and native limits", async () => {
  const sharp = (await import("sharp")).default;
  const created = await createWorkspace("test-user", "Pictures");
  let w = created;
  const save = async (operation: Parameters<typeof commitWorkspace>[3]) =>
    (w = await commitWorkspace(
      "test-user",
      created.id,
      w.revision,
      operation,
      randomUUID(),
    ));
  await save({
    type: "saveProject",
    project: { name: "Shots", key: "SHOT", color: 0, description: "" },
  });
  const stage = async (png: Buffer) => {
    const upload = randomUUID(),
      data = png.toString("base64"),
      size = 3_000_000,
      total = Math.ceil(data.length / size);
    for (let index = 0; index < total; index++)
      await stagePictureChunk(
        "test-user",
        created.id,
        upload,
        index,
        total,
        data.slice(index * size, (index + 1) * size),
      );
    return upload;
  };
  // Half-transparent red over a clear background.
  const transparent = await sharp({
    create: {
      width: 3,
      height: 2,
      channels: 4,
      background: { r: 255, g: 0, b: 0, alpha: 0.5 },
    },
  })
    .png()
    .toBuffer();
  const issue = {
    ...blankIssue(w.projects[0].id),
    title: "Screenshot",
    description: "Steps **stay** Markdown",
  };
  const upload = await stage(transparent);
  await save({
    type: "saveIssue",
    issue,
    pictures: { keep: [], add: [{ upload, id: "1a-1" }] },
  });
  const saved = w.issues[0];
  assert.equal(saved.description, issue.description);
  assert.deepEqual(saved.pictures, [{ id: "1a-1", width: 3, height: 2 }]);
  const bytes = await loadPicture("test-user", created.id, saved.id, "1a-1");
  assert.deepEqual(bytes, transparent);
  const { data } = await sharp(bytes)
    .raw()
    .toBuffer({ resolveWithObject: true });
  assert.deepEqual([...data.subarray(0, 4)], [255, 0, 0, 128]);
  const stored = await (
    await database()
  )
    .db(created.id)
    .collection<MongoRecord>("pictures")
    .findOne({ _id: `${saved.id}:1a-1` });
  assert.equal(stored?.issue_id, saved.id);
  assert.equal(
    stored?.base64_sha256,
    createHash("sha256").update(transparent.toString("base64")).digest("hex"),
  );
  // Used uploads are cleared; a reused upload ID no longer resolves.
  await assert.rejects(
    save({
      type: "saveIssue",
      issue: { ...issue, id: saved.id },
      pictures: { keep: ["1a-1"], add: [{ upload, id: "1a-2" }] },
    }),
    /finish uploading/,
  );

  const before = await loadWorkspace("test-user", created.id);
  const wide = await sharp({
    create: { width: 8193, height: 1, channels: 4, background: "#000" },
  })
    .png()
    .toBuffer();
  await assert.rejects(
    save({
      type: "saveIssue",
      issue: { ...issue, id: saved.id },
      pictures: {
        keep: ["1a-1"],
        add: [{ upload: await stage(wide), id: "1a-3" }],
      },
    }),
    /8192 pixels per side/,
  );
  const huge = randomUUID();
  for (let index = 0; index < 4; index++)
    await stagePictureChunk(
      "test-user",
      created.id,
      huge,
      index,
      4,
      "A".repeat(3_000_000),
    );
  await assert.rejects(
    save({
      type: "saveIssue",
      issue: { ...issue, id: saved.id },
      pictures: { keep: ["1a-1"], add: [{ upload: huge, id: "1a-4" }] },
    }),
    /8 MB as PNG/,
  );
  await assert.rejects(
    stagePictureChunk("test-user", created.id, randomUUID(), 0, 5, "AAAA"),
    /8 MB as PNG/,
  );
  const many = await Promise.all(
    Array.from({ length: 8 }, () => stage(transparent)),
  );
  await assert.rejects(
    save({
      type: "saveIssue",
      issue: { ...issue, id: saved.id },
      pictures: {
        keep: ["1a-1"],
        add: many.map((upload, i) => ({ upload, id: `2b-${i}` })),
      },
    }),
    /up to 8 pictures/,
  );
  await assert.rejects(
    stagePictureChunk("outsider", created.id, randomUUID(), 0, 1, "AAAA"),
    /access/,
  );
  assert.deepEqual(await loadWorkspace("test-user", created.id), before);

  // Removing a picture deletes its record; saves without picture changes keep them.
  await save({
    type: "saveIssue",
    issue: { ...issue, id: saved.id, title: "Kept" },
  });
  assert.equal(w.issues[0].pictures.length, 1);
  await save({
    type: "saveIssue",
    issue: { ...issue, id: saved.id },
    pictures: { keep: [], add: [] },
  });
  assert.deepEqual(w.issues[0].pictures, []);
  await assert.rejects(
    loadPicture("test-user", created.id, saved.id, "1a-1"),
    /not found/,
  );
});
test("workspace deletion is owner-only, permanent, fenced, and resumable", async () => {
  const client = await database();
  const accounts = client.db("tackle_users");
  await accounts
    .collection("user_auth")
    .insertOne({ username: "deletion-member" });
  const requestId = randomUUID();
  const created = await createWorkspace("test-user", "Doomed", requestId);
  const member = await commitWorkspace(
    "test-user",
    created.id,
    created.revision,
    { type: "addMember", username: "deletion-member" },
    randomUUID(),
  );
  await assert.rejects(
    deleteWorkspace("deletion-member", created.id, "Doomed"),
    (e: { status?: number; message: string }) =>
      e.status === 403 && /owner/.test(e.message),
  );
  await assert.rejects(
    deleteWorkspace("test-user", created.id, "doomed"),
    /exactly/,
  );
  assert.deepEqual(
    (await loadWorkspace("deletion-member", created.id)).members,
    ["test-user", "deletion-member"],
  );

  await deleteWorkspace("test-user", created.id, " Doomed ");
  const names = (await client.db().admin().listDatabases()).databases.map(
    (d) => d.name,
  );
  assert.ok(!names.includes(created.id));
  for (const user of ["test-user", "deletion-member"])
    assert.ok(!(await listWorkspaces(user)).some((w) => w.id === created.id));
  const receipt = await accounts
    .collection<MongoRecord>("workspace_lifecycle")
    .findOne({ _id: created.id });
  assert.equal(receipt?.deleted, true);
  assert.equal(receipt?.pending, false);
  assert.deepEqual(Object.keys(receipt ?? {}).sort(), [
    "_id",
    "deleted",
    "generation",
    "owner_hash",
    "pending",
  ]);
  // A stale client with the old revision or request ID cannot recreate it.
  await assert.rejects(
    commitWorkspace(
      "test-user",
      created.id,
      member.revision,
      { type: "renameWorkspace", name: "Back" },
      randomUUID(),
    ),
    /access|deleted/,
  );
  await assert.rejects(
    createWorkspace("test-user", "Doomed", requestId),
    /permanently deleted/,
  );
  assert.ok(
    !(await client.db().admin().listDatabases()).databases.some(
      (d) => d.name === created.id,
    ),
  );

  // An interrupted deletion (receipt written, database not yet dropped)
  // finishes when the owner opens the app again; others cannot finish it.
  const interrupted = await createWorkspace("test-user", "Interrupted");
  await accounts.collection<MongoRecord>("workspace_lifecycle").updateOne(
    { _id: interrupted.id },
    {
      $set: {
        deleted: true,
        pending: true,
        owner_hash: createHash("sha256").update("test-user").digest("hex"),
      },
    },
  );
  await assert.rejects(
    deleteWorkspace("deletion-member", interrupted.id, ""),
    /owner/,
  );
  await resumeWorkspaceDeletions("test-user");
  assert.ok(
    !(await client.db().admin().listDatabases()).databases.some(
      (d) => d.name === interrupted.id,
    ),
  );
  assert.equal(
    (
      await accounts
        .collection<MongoRecord>("workspace_lifecycle")
        .findOne({ _id: interrupted.id })
    )?.pending,
    false,
  );
  assert.ok(
    !(await listWorkspaces("test-user")).some((w) => w.id === interrupted.id),
  );
});
test("only the owner removes collaborators, who lose access while assignments stay", async () => {
  const client = await database();
  await client
    .db("tackle_users")
    .collection("user_auth")
    .insertMany([{ username: "removal-a" }, { username: "removal-b" }]);
  let w = await createWorkspace("test-user", "Shared");
  const commit = async (
    operation: Parameters<typeof commitWorkspace>[3],
    actor = "test-user",
  ) =>
    (w = await commitWorkspace(
      actor,
      w.id,
      w.revision,
      operation,
      randomUUID(),
    ));
  await commit({ type: "addMember", username: "removal-a" });
  await commit({ type: "addMember", username: "removal-b" });
  await commit({
    type: "saveProject",
    project: { name: "Shared", key: "SH", color: 0, description: "" },
  });
  await commit({
    type: "saveIssue",
    issue: {
      ...blankIssue(w.projects[0].id),
      title: "Assigned",
      assignee: "removal-a",
    },
  });
  await assert.rejects(
    commit({ type: "removeMember", username: "removal-b" }, "removal-a"),
    (e: { status?: number; message: string }) =>
      e.status === 403 && /owner/.test(e.message),
  );
  await assert.rejects(
    commit({ type: "removeMember", username: "test-user" }),
    /owner cannot be removed/,
  );
  await commit({ type: "removeMember", username: "removal-a" });
  assert.deepEqual(w.members, ["test-user", "removal-b"]);
  assert.equal(w.issues[0].assignee, "removal-a");
  await assert.rejects(loadWorkspace("removal-a", w.id), /access/);
  assert.ok(!(await listWorkspaces("removal-a")).some((x) => x.id === w.id));
  assert.deepEqual((await loadWorkspace("removal-b", w.id)).members, [
    "test-user",
    "removal-b",
  ]);
  // The removed user's stale queued change is refused.
  await assert.rejects(
    commitWorkspace(
      "removal-a",
      w.id,
      w.revision,
      { type: "renameWorkspace", name: "Mine" },
      randomUUID(),
    ),
    /access/,
  );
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
