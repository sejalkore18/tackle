import { randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import path from "node:path";

export const dynamic = "force-static";

export async function GET() {
  // Prerendered once per build so Safari detects updates even if the worker's
  // source did not change. The script URL and registration scope stay stable.
  const worker = await readFile(
    path.join(process.cwd(), "src", "service-worker.js"),
    "utf8",
  );
  return new Response(`const BUILD_ID = "${randomUUID()}";\n${worker}`, {
    headers: { "Content-Type": "application/javascript; charset=utf-8" },
  });
}
