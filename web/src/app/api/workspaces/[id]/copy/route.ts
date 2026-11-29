import type { NextRequest } from "next/server";
import { z } from "zod";
import { recordId, workspaceId } from "../../../../../lib/model";
import { sessionUser } from "../../../../../server/auth";
import { copyProject } from "../../../../../server/database";
import { body, checkOrigin, handle, json } from "../../../../../server/http";
export const runtime = "nodejs";
export const dynamic = "force-dynamic";
const copyRequest = z
  .object({
    project: recordId,
    target: workspaceId,
    key: z.string().max(64),
    requestId: z.string().uuid(),
  })
  .strict();
export async function POST(
  request: NextRequest,
  context: { params: Promise<{ id: string }> },
) {
  return handle(async () => {
    checkOrigin(request);
    const username = await sessionUser(request),
      id = workspaceId.parse((await context.params).id);
    const { project, target, key, requestId } = copyRequest.parse(
      await body(request),
    );
    return json(
      await copyProject(username, id, project, target, key, requestId),
    );
  });
}
