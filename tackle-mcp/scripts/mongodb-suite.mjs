// Run the full test suite, including the MongoDB workflow tests, against a
// disposable in-memory replica set: `npm run test:mongodb`. The file name must
// stay outside node --test's default patterns (test-*.mjs, test/**) or it runs itself.
//
// Keep the child asynchronous. mongod writes its logs to pipes owned by this
// process, and a blocking call such as spawnSync stops the event loop from
// draining them. Once about 64 KB of logs pile up, mongod blocks on write and
// later tests time out with server selection errors.
import { spawn } from "node:child_process";
import { MongoMemoryReplSet } from "mongodb-memory-server";

process.env.MONGOMS_DOWNLOAD_DIR ??= "/tmp/tackle-mongodb-binaries";
const replica = await MongoMemoryReplSet.create({ replSet: { count: 1 } });
let code = 1;
try {
  const child = spawn(process.execPath, ["--test", ...process.argv.slice(2)], {
    cwd: new URL("..", import.meta.url),
    env: { ...process.env, TACKLE_TEST_MONGODB_URI: replica.getUri() },
    stdio: "inherit",
  });
  for (const signal of ["SIGINT", "SIGTERM"]) {
    process.on(signal, () => child.kill(signal));
  }
  code = await new Promise((resolve, reject) => {
    child.once("error", reject);
    child.once("exit", (status, signal) => resolve(status ?? (signal ? 1 : 0)));
  });
} finally {
  await replica.stop();
}
process.exit(code);
