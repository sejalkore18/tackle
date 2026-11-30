import { spawn } from "node:child_process";
import { MongoMemoryReplSet } from "mongodb-memory-server";
import { MongoClient } from "mongodb";
import { hash } from "@node-rs/argon2";
import { readFileSync } from "node:fs";
import { id, nativeRecords } from "./fixtures";
process.env.MONGOMS_DOWNLOAD_DIR = "/tmp/tackle-mongodb-binaries";
const replica = await MongoMemoryReplSet.create({ replSet: { count: 1 } });
const client = await new MongoClient(replica.getUri()).connect();
const r = nativeRecords();
r.metadata.collaborators = ["test-user-mobile", "test-user-sync"];
for (const [collection, documents] of Object.entries({
  workspace_metadata: [r.metadata],
  projects: r.projects,
  issues: r.issues,
}))
  await client.db(id).collection(collection).insertMany(documents);
// Read-only views (filters) and project copies get private copies of the
// fixture so other tests' edits never change what they see.
async function seedPrivate(db: string, owner: string) {
  const records = nativeRecords();
  Object.assign(records.metadata, {
    _id: db,
    workspace_id: db,
    username: owner,
    owner,
  });
  for (const [collection, documents] of Object.entries({
    workspace_metadata: [records.metadata],
    projects: records.projects,
    issues: records.issues,
    pictures: records.pictures,
  }))
    if (documents.length)
      await client.db(db).collection(collection).insertMany(documents);
  return records;
}
const viewId = "0123456789abcdef01234568",
  copyId = "0123456789abcdef01234569",
  picturesId = "0123456789abcdef0123456a";
await seedPrivate(viewId, "test-user-views");
await seedPrivate(copyId, "test-user-copy");
await seedPrivate(picturesId, "test-user-pictures");
for (const db of [id, viewId, copyId, picturesId]) {
  await client.db(db).createCollection("pictures");
  await client.db(db).createCollection("web_mutations");
}
// PLT-1 in the copy source has a full-resolution native picture.
const png = readFileSync(
  new URL("../../assets/Tackle-mark.png", import.meta.url),
);
await client
  .db(copyId)
  .collection("issues")
  .updateOne(
    { _id: "5" as never },
    { $set: { picture_ids: ["5:native-picture"] } },
  );
await client
  .db(copyId)
  .collection("pictures")
  .insertOne({
    _id: "5:native-picture" as never,
    issue_id: "5",
    id: "native-picture",
    width: png.readUInt32BE(16),
    height: png.readUInt32BE(20),
    png_base64: png.toString("base64"),
  });
await client.db("tackle_users").createCollection("workspace_lifecycle");
await client
  .db("tackle_users")
  .collection("user_workspaces")
  .insertMany([
    { username: "test-user", workspace_ids: [id] },
    { username: "test-user-mobile", workspace_ids: [id] },
    { username: "test-user-sync", workspace_ids: [id] },
    { username: "test-user-views", workspace_ids: [viewId] },
    { username: "test-user-copy", workspace_ids: [copyId] },
    { username: "test-user-pictures", workspace_ids: [picturesId] },
  ]);
await client
  .db("tackle_users")
  .collection("user_auth")
  .insertMany(
    await Promise.all(
      // test-user-guest starts with no workspaces; collaborator tests invite it.
      [
        "test-user",
        "test-user-mobile",
        "test-user-sync",
        "test-user-guest",
        "test-user-views",
        "test-user-copy",
        "test-user-pictures",
      ].map(async (username) => ({
        username,
        password_hash: await hash("test-password-only"),
      })),
    ),
  );
await client.close();
const child = spawn(
  process.execPath,
  [
    "node_modules/next/dist/bin/next",
    "start",
    "--hostname",
    "127.0.0.1",
    "--port",
    "3100",
  ],
  {
    stdio: "inherit",
    env: {
      ...process.env,
      TACKLE_MONGODB_URI: replica.getUri(),
      TACKLE_APP_ORIGIN: "http://127.0.0.1:3100",
    },
  },
);
let stopping = false;
async function stop() {
  if (stopping) return;
  stopping = true;
  child.kill("SIGTERM");
  await replica.stop();
}
process.on("SIGINT", () => {
  void stop().then(() => process.exit());
});
process.on("SIGTERM", () => {
  void stop().then(() => process.exit());
});
child.on("exit", (code) => {
  void stop().then(() => process.exit(code ?? 1));
});
