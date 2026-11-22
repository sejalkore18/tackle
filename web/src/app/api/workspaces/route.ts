import type { NextRequest } from "next/server";
import { z } from "zod";
import { sessionUser } from "../../../server/auth";
import { createWorkspace, listWorkspaces } from "../../../server/database";
import { body, checkOrigin, handle, json } from "../../../server/http";
export const runtime = "nodejs";
export const dynamic = "force-dynamic";
export async function GET(request: NextRequest) {
  return handle(async () => {
    const username = await sessionUser(request);
    const workspaces = await listWorkspaces(username);
    return json(
      request.nextUrl.searchParams.get("session") === "1"
        ? { username, workspaces }
        : workspaces,
    );
  });
}
export async function POST(request: NextRequest) {
  return handle(async () => {
    checkOrigin(request);
    const username = await sessionUser(request);
    const { name, requestId } = z
      .object({
        name: z.string().trim().min(1).max(4000),
        requestId: z.string().uuid(),
      })
      .strict()
      .parse(await body(request));
    return json(await createWorkspace(username, name, requestId), 201);
  });
}
