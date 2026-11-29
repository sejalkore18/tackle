import type { NextRequest } from "next/server";
import { AppError } from "../../../../lib/errors";
import { mutationRequest, workspaceId } from "../../../../lib/model";
import { sessionUser } from "../../../../server/auth";
import { z } from "zod";
import {
  commitWorkspace,
  deleteWorkspace,
  loadWorkspace,
} from "../../../../server/database";
import {
  body,
  checkOrigin,
  handle,
  json,
  privateHeaders,
} from "../../../../server/http";
export const runtime = "nodejs";
export const dynamic = "force-dynamic";
type Context = { params: Promise<{ id: string }> };
export async function GET(request: NextRequest, context: Context) {
  return handle(async () => {
    const workspace = await loadWorkspace(
      await sessionUser(request),
      workspaceId.parse((await context.params).id),
      {
        current: request.headers.get("x-tackle-workspace-version"),
        verifyPictures:
          request.nextUrl.searchParams.get("verifyPictures") === "1",
      },
    );
    return workspace
      ? json(workspace)
      : new Response(null, { status: 204, headers: privateHeaders });
  });
}
export async function POST(request: NextRequest, context: Context) {
  return handle(async () => {
    checkOrigin(request);
    const username = await sessionUser(request),
      id = workspaceId.parse((await context.params).id);
    const { account, revision, operation, requestId } = mutationRequest.parse(
      await body(request),
    );
    if (account !== undefined && account !== username)
      throw new AppError(
        "The signed-in account changed. Sign in again to resume these changes.",
        401,
      );
    return json(
      await commitWorkspace(username, id, revision, operation, requestId),
    );
  });
}
export async function DELETE(request: NextRequest, context: Context) {
  return handle(async () => {
    checkOrigin(request);
    const username = await sessionUser(request),
      id = workspaceId.parse((await context.params).id);
    const { confirmation } = z
      .object({ confirmation: z.string().max(4000) })
      .strict()
      .parse(await body(request));
    await deleteWorkspace(username, id, confirmation);
    return json({ deleted: id });
  });
}
