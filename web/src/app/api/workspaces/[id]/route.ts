import type { NextRequest } from "next/server";
import { mutationRequest, workspaceId } from "../../../../lib/model";
import { sessionUser } from "../../../../server/auth";
import { commitWorkspace, loadWorkspace } from "../../../../server/database";
import { body, checkOrigin, handle, json } from "../../../../server/http";
export const runtime = "nodejs";
export const dynamic = "force-dynamic";
type Context = { params: Promise<{ id: string }> };
export async function GET(request: NextRequest, context: Context) {
  return handle(async () =>
    json(
      await loadWorkspace(
        await sessionUser(request),
        workspaceId.parse((await context.params).id),
      ),
    ),
  );
}
export async function POST(request: NextRequest, context: Context) {
  return handle(async () => {
    checkOrigin(request);
    const username = await sessionUser(request),
      id = workspaceId.parse((await context.params).id);
    const { revision, operation, requestId } = mutationRequest.parse(
      await body(request),
    );
    return json(
      await commitWorkspace(username, id, revision, operation, requestId),
    );
  });
}
