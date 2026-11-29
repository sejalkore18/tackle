import { spawn } from "node:child_process";
import { MongoMemoryReplSet } from "mongodb-memory-server";
import { MongoClient } from "mongodb";
import { hash } from "@node-rs/argon2";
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
await client.db(id).createCollection("pictures");
await client.db(id).createCollection("web_mutations");
await client.db("tackle_users").createCollection("workspace_lifecycle");
await client
  .db("tackle_users")
  .collection("user_workspaces")
  .insertMany([
    { username: "test-user", workspace_ids: [id] },
    { username: "test-user-mobile", workspace_ids: [id] },
    { username: "test-user-sync", workspace_ids: [id] },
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
