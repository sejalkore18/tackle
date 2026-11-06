import { serveStdio } from "@modelcontextprotocol/server/stdio";
import { MongoClient } from "mongodb";
import { createServer } from "./server.js";
import { Tackle, workspaceIdPattern } from "./tackle.js";

async function main() {
  const uri = process.env.TACKLE_MONGODB_URI?.trim();
  const workspaceId = process.env.TACKLE_WORKSPACE_ID?.trim() || undefined;
  const username = process.env.TACKLE_USERNAME?.trim() || undefined;
  if (!uri || (!username && !workspaceId) || (workspaceId && !workspaceIdPattern.test(workspaceId))) {
    console.error("Set TACKLE_MONGODB_URI and TACKLE_USERNAME, or use TACKLE_WORKSPACE_ID (24 lowercase hex characters) for one workspace.");
    process.exitCode = 1;
    return;
  }

  const client = new MongoClient(uri, {
    useBigInt64: true,
    serverSelectionTimeoutMS: 5_000,
    socketTimeoutMS: 15_000,
  });
  const tackle = new Tackle(client, { username, workspaceId });
  const handle = serveStdio(() => createServer(tackle));
  try {
    await new Promise<void>((resolve) => {
      const stop = () => resolve();
      process.stdin.once("end", stop);
      process.stdin.once("close", stop);
      process.once("SIGINT", stop);
      process.once("SIGTERM", stop);
    });
  } finally {
    await handle.close();
    await client.close();
  }
}

main().catch(() => {
  console.error("Tackle MCP could not start. Check the MongoDB URI and server configuration.");
  process.exitCode = 1;
});
